//! SPEC §8.12 S+ #4.1 Profe Yates Prime (R4440003, R4440004).
//! Yates's text through v0.6.9n (R4440004), built by #4's `exile_then` and `exile_traps`, which #4's
//! kept script shares. The Cry exiles one declared permanent of either side (R81, TG #26's pick,
//! R3996000): face-up, no CN tag, name and worn-face text holding M, O, U, S and E in either case
//! (R4154100); a face-down card is never offered (R33). With none the Cry still summons its traps
//! (R90): independent `summon_random` draws of non-token Traps/Field Traps, face down in the leftmost
//! open backrow zone (R3567001), none Radiant. A Prime: any Prime pool (R1421).

use jackioh_engine::prelude::*;

use super::c004_profe_yates::{exile_then, exile_traps};

pub const ID: &str = "stinkyscapeplus-004-1";

pub fn script() -> CardScripts {
    CardScripts {
        base: exile_then(false, exile_traps),
        radiant: exile_then(true, exile_traps),
    }
}

// S+ #4.1 Profe Yates Prime — SPEC §8.12 row 4.1 (R4440004; R4154100, R3996000, R3567001).
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    use crate::{filler, merged, scenario};

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const YATES: &str = "stinkyscapeplus-004"; // Profe Yates
    const STOCKPILE: &str = "core-005"; // Stockpile
    const MANA_WELL: &str = "core-006"; // Mana Well
    const MUSHROOM: &str = "classicplus-020"; // Mushroom Power
    const VANILLA: &str = "core-008"; // Mr. Vanilla
    const SPECIESIST: &str = "core-002"; // Speciesist
    const LAR: &str = "classicplus-076"; // Brother Lar
    const TIMMY: &str = "core-011"; // Tempo Timmy
    const SHADOWSTEP: &str = "classic-014"; // Shadowstep

    const BASE_TRAPS: usize = 1;
    const RADIANT_TRAPS: usize = 3;

    fn backrow_count(s: &Scenario, player: PlayerId) -> usize {
        s.state().players[player].backrow.iter().flatten().count()
    }

    fn exile_count(s: &Scenario, player: PlayerId) -> usize {
        s.pile(player, "exile").len()
    }

    fn facing(seed: &str, radiant: bool, mine: Value, theirs: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "mana": 10,
                "hand": [{ "def": ID, "radiant": radiant }],
                "field": mine,
                "library": filler(4),
            },
            "p2": merged(json!({ "library": filler(4) }), theirs),
        }))
    }

    fn played(seed: &str, radiant: bool) -> Scenario {
        let mut s = facing(
            seed,
            radiant,
            json!([]),
            json!({ "backrow": [{ "def": MANA_WELL, "lane": 1 }] }),
        );
        let well = s.backrow(P2, 1).expect("p2's Mana Well").id;
        s.play(ID, json!({ "zone": 1, "targets": pick::id(&well) }));
        s
    }

    fn pickable(s: &Scenario) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for id in pick::instance_ids(&s.play_targets(ID)) {
            if !out.contains(&id) {
                out.push(id);
            }
        }
        out
    }

    fn sets_traps(s: &Scenario, count: usize) {
        let traps: Vec<CardInstance> = s.state().players[P1].backrow.iter().flatten().cloned().collect();
        assert_eq!(traps.len(), count);
        for trap in &traps {
            assert!(trap.face_up != Some(true), "face down");
            assert!(!trap.radiant, "{}", trap.def_id);
            assert!(
                matches!(
                    crate::card_def(&trap.def_id).type_,
                    CardType::Trap | CardType::FieldTrap
                ),
                "a Trap"
            );
        }
    }

    #[test]
    fn r4440004_it_is_profe_yates_s_prime_a_token_printed_legendary_with_its_old_text() {
        crate::register_all();
        let prime = crate::card_def(ID);
        let yates = crate::card_def(YATES);
        assert_eq!(prime.name, format!("{} Prime", yates.name));
        assert!(prime.token);
        assert_eq!(prime.rarity, Rarity::Token);
        assert_eq!(prime.printed_rarity, Some(PrintedRarity::Legendary));
        assert_eq!(prime.cost, CardCost::Fixed(2));
        // Yates's tags, the Prime in place of the Catalyst.
        for tag in [Tag::Human, Tag::Felinor, Tag::Acclaimed, Tag::Prime, Tag::Token] {
            assert!(prime.tags.contains(&tag), "{tag:?}");
        }
        assert!(!prime.tags.contains(&Tag::Catalyst));
        assert!(yates.tags.contains(&Tag::Catalyst));
        let exile = "Cry: Exile a permanent with M, O, U, S and E in its name and text (CN cards are immune).";
        assert_eq!(prime.base.text, format!("{exile} Then summon a random Trap."));
        assert_eq!(prime.radiant.text, format!("{exile} Then summon three random Traps."));
        let scripts = script();
        assert!(scripts.base.activations.is_empty());
        assert!(scripts.radiant.activations.is_empty());
    }

    #[test]
    fn r4440004_r1421_it_is_in_the_prime_pool() {
        crate::register_all();
        let ids: Vec<String> = crate::query::query(&json_as(json!({ "tags": ["Prime"] })))
            .iter()
            .map(|def| def.id.clone())
            .collect();
        assert!(ids.contains(&ID.to_string()), "{ids:?}");
    }

    #[test]
    fn r4154100_r4440004_it_exiles_a_declared_permanent_whose_name_and_text_hold_m_o_u_s_and_e() {
        for radiant in [false, true] {
            // Speciesist's letters are split between its name and its text; Mushroom Power's name
            // holds all five.
            let mut s = facing(
                "s004-1-mouse",
                radiant,
                json!([{ "def": MUSHROOM, "lane": 2 }]),
                json!({ "field": [{ "def": SPECIESIST, "lane": 4 }], "hand": [STOCKPILE] }),
            );
            let theirs = s.unit_at(P2, 4).id;
            let mine = s.unit_at(P1, 2).id;
            assert_eq!(pickable(&s), vec![mine.clone(), theirs.clone()], "radiant {radiant}");
            s.play(ID, json!({ "zone": 1, "targets": pick::id(&theirs) }));
            s.expect_in_zone(theirs.as_str(), "exile");
            // One permanent, and nothing off the field: Stockpile stays in p2's hand.
            assert_eq!(exile_count(&s, P1) + exile_count(&s, P2), 1, "radiant {radiant}");
            assert!(s.hand(P2).iter().any(|card| card.def_id == STOCKPILE));
            assert!(s.unit(P1, 2).is_some_and(|unit| unit.def_id == MUSHROOM));
        }
    }

    #[test]
    fn r4154100_its_pick_may_be_a_permanent_of_its_own_side() {
        let mut s = facing(
            "s004-1-mouse-own",
            false,
            json!([{ "def": MUSHROOM, "lane": 2 }]),
            json!({ "field": [{ "def": VANILLA, "lane": 4 }] }),
        );
        let mine = s.unit_at(P1, 2).id;
        s.play(ID, json!({ "zone": 1, "targets": pick::id(&mine) }));
        s.expect_in_zone(mine.as_str(), "exile");
        assert!(s.unit(P2, 4).is_some(), "the enemy Unit stands");
    }

    #[test]
    fn r4154100_a_permanent_missing_a_letter_is_neither_offered_nor_accepted() {
        let mut s = facing(
            "s004-1-mouse-missing",
            false,
            json!([]),
            json!({ "field": [{ "def": VANILLA, "lane": 4 }, { "def": SPECIESIST, "lane": 5 }] }),
        );
        let vanilla = s.unit_at(P2, 4).id;
        let speciesist = s.unit_at(P2, 5).id;
        assert_eq!(pickable(&s), vec![speciesist]);
        s.expect_refused(|s| s.play(ID, json!({ "zone": 1, "targets": pick::id(&vanilla) })));
        s.expect_in_zone(vanilla.as_str(), "field");
    }

    #[test]
    fn r4154100_the_text_read_is_the_face_the_card_wears() {
        // Tempo Timmy's base face prints "Rush" (its U); its Radiant face prints "Charge" instead.
        let mut s = facing(
            "s004-1-mouse-face",
            false,
            json!([]),
            json!({
                "field": [
                    { "def": TIMMY, "lane": 4 },
                    { "def": TIMMY, "radiant": true, "lane": 5 },
                ],
            }),
        );
        let base = s.unit_at(P2, 4).id;
        let radiant = s.unit_at(P2, 5).id;
        assert_eq!(pickable(&s), vec![base]);
        s.expect_refused(|s| s.play(ID, json!({ "zone": 1, "targets": pick::id(&radiant) })));
    }

    #[test]
    fn r4154100_a_cn_card_is_immune_whatever_its_letters() {
        // Brother Lar's name and text hold all five, and it is CN.
        let mut s = facing(
            "s004-1-mouse-cn",
            false,
            json!([{ "def": LAR, "lane": 2 }]),
            json!({ "field": [{ "def": LAR, "lane": 4 }, { "def": SPECIESIST, "lane": 5 }] }),
        );
        let lar = s.unit_at(P2, 4).id;
        let speciesist = s.unit_at(P2, 5).id;
        assert_eq!(pickable(&s), vec![speciesist]);
        s.expect_refused(|s| s.play(ID, json!({ "zone": 1, "targets": pick::id(&lar) })));
        s.expect_in_zone(lar.as_str(), "field");
    }

    #[test]
    fn r4154100_a_face_down_card_is_never_offered_a_face_up_one_is() {
        // Shadowstep's name and text hold all five: face-down, on either side, it is hidden and never
        // offered (to its own controller neither); face-up it may be exiled.
        let mut s = scenario(json!({
            "seed": "s004-1-mouse-face-down",
            "p1": {
                "mana": 10,
                "hand": [ID],
                "backrow": [{ "def": SHADOWSTEP, "faceUp": false, "lane": 2 }],
                "library": filler(4),
            },
            "p2": {
                "backrow": [
                    { "def": SHADOWSTEP, "faceUp": false, "lane": 3 },
                    { "def": SHADOWSTEP, "faceUp": true, "lane": 4 },
                ],
                "library": filler(4),
            },
        }));
        let hidden = s.backrow(P2, 3).expect("the face-down Trap").id;
        let shown = s.backrow(P2, 4).expect("the face-up Trap").id;
        assert_eq!(pickable(&s), vec![shown.clone()]);
        s.expect_refused(|s| s.play(ID, json!({ "zone": 1, "targets": pick::id(&hidden) })));
        s.play(ID, json!({ "zone": 1, "targets": pick::id(&shown) }));
        s.expect_in_zone(shown.as_str(), "exile");
        s.expect_in_zone(hidden.as_str(), "field");
    }

    #[test]
    fn r4154100_with_none_eligible_the_play_names_none_and_the_traps_still_come() {
        for (radiant, traps) in [(false, BASE_TRAPS), (true, RADIANT_TRAPS)] {
            let mut s = scenario(json!({
                "seed": "s004-1-mouse-none",
                "p1": {
                    "mana": 10,
                    "hand": [{ "def": ID, "radiant": radiant }],
                    "field": [{ "def": LAR, "lane": 2 }],
                    "library": filler(4),
                },
                "p2": {
                    "field": [{ "def": VANILLA, "lane": 4 }],
                    "backrow": [{ "def": SHADOWSTEP, "faceUp": false, "lane": 3 }],
                    "library": filler(4),
                },
            }));
            assert!(s.can_play(ID), "radiant {radiant}");
            assert!(pickable(&s).is_empty(), "radiant {radiant}");
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(exile_count(&s, P1) + exile_count(&s, P2), 0);
            assert_eq!(backrow_count(&s, P1), traps, "radiant {radiant}");
        }
    }

    #[test]
    fn r4154100_while_one_is_eligible_every_play_names_one() {
        let s = facing(
            "s004-1-mouse-must",
            false,
            json!([]),
            json!({ "field": [{ "def": VANILLA, "lane": 4 }, { "def": SPECIESIST, "lane": 5 }] }),
        );
        let plays = nonempty(s.plays_of(ID), "the Prime's plays");
        for play in &plays {
            let ActionBody::Play { targets, .. } = play else {
                unreachable!()
            };
            assert_eq!(targets.as_ref().map(Vec::len), Some(1), "{play:?}");
        }
    }

    #[test]
    fn r3996000_the_exile_comes_first_so_a_trap_takes_the_zone_it_freed() {
        // p1's backrow is full; the Prime exiles one of p1's own Mana Wells and one Trap fits.
        let mut s = scenario(json!({
            "seed": "s004-1-then",
            "p1": {
                "mana": 10,
                "hand": [ID],
                "backrow": [MANA_WELL, MANA_WELL, MANA_WELL, MANA_WELL, MANA_WELL],
                "library": filler(4),
            },
            "p2": { "library": filler(4) },
        }));
        let well = s.backrow(P1, 3).expect("p1's Mana Well").id;
        s.play(ID, json!({ "zone": 1, "targets": pick::id(&well) }));
        s.expect_in_zone(well.as_str(), "exile");
        let trap = s.backrow(P1, 3).expect("a Trap in the freed zone");
        assert!(matches!(
            crate::card_def(&trap.def_id).type_,
            CardType::Trap | CardType::FieldTrap
        ));
        assert_eq!(backrow_count(&s, P1), 5);
    }

    #[test]
    fn r3567001_r4440004_base_sets_one_face_down_trap() {
        sets_traps(&played("s004-1-traps", false), BASE_TRAPS);
    }

    #[test]
    fn r3567001_r4440004_radiant_sets_three_traps_none_of_them_radiant() {
        // The Traps are random, and one may leave at once (C #88 Siphon Squad Tributes itself while the
        // opponent has no Units, R403): the first seed where none does, searched for (#848).
        let seed = seed_where("s004-1-traps-radiant", |seed| {
            !played(seed, true)
                .events()
                .iter()
                .any(|event| matches!(event, GameEvent::Destroyed { def_id, .. } if def_id != ID))
        });
        sets_traps(&played(&seed, true), RADIANT_TRAPS);
    }

    #[test]
    fn it_is_a_6_6_and_radiant_12_12() {
        for (radiant, stats) in [(false, 6), (true, 12)] {
            let mut s = played("s004-1-stats", radiant);
            let prime = s.unit_at(P1, 1).id;
            s.expect_stats(&prime, json!({ "attack": stats, "health": stats }));
        }
    }
}
