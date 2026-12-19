//! #67 Zoomerbin Oomen (SPEC §8.3, §3.1, §3.2, §5.1, R1, R33, R47, R60, R97, R177, R275, R380, R1420, R81).
//! §3.1: "this lane" is the Cry unit's lane (`slot_of`). R47: an occupied zone fizzles the summon and the
//! unit still enters; a Locked zone takes it (R688); `summon` does both, so this card grows no check. §3.2,
//! R33: the trap is face-down; R1: a summon pays nothing. Radiant's pool includes #85, flag set (§5.2, R275).
//! `TRAP_TYPES` is "Trap" and "Field Trap": filters match `def.type` exactly, SPEC reads "Field Trap counts
//! as Trap" (§8 #51, R35, R61). `summon_random` draws the def (§5 index order, §5.1, §9.3, R60), never a
//! card file (rules 4, 5).

use jackioh_engine::effects::summon_random;
use jackioh_engine::prelude::*;

use crate::query::{CardQuery, TRAP_TYPES};

pub const ID: &str = "core-067";

/// §5.1's `cost` reads a def's cost out of play (R65).
const TRAP_COST: i32 = 1;

fn one_cost_traps() -> CardQuery {
    json_as(json!({ "type": TRAP_TYPES, "cost": TRAP_COST }))
}

fn any_trap() -> CardQuery {
    json_as(json!({ "type": TRAP_TYPES }))
}

/// One factory for both faces (the pool; whether the trap comes Radiant). §10.9: the hook's one read is `slot_of`.
fn oomen(pool: CardQuery, radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let Some(self_) = ctx.live_self() else {
                return vec![];
            };
            let at = slot_of(ctx.state, self_);
            // Off the field there is no "this lane" (§3.1).
            let Some(at) = at else {
                return vec![];
            };
            vec![summon_random(json_as(json!({
                "query": pool,
                "player": "self",
                "lane": at.lane,
                "radiant": radiant,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: oomen(one_cost_traps(), false),
        radiant: oomen(any_trap(), true),
    }
}

// Radiant: every trap of every set, summoned Radiant, hidden face and all (R33, R97, R177).
#[cfg(test)]
mod tests {
    use crate::testing::*;

    use crate::query::{CardQuery, TRAP_TYPES};

    const OOMEN: &str = "core-067"; // Zoomerbin Oomen: Human
    const SIPHON_SQUAD: &str = "classic-088"; // Siphon Squad: Field Trap that Tributes itself while the opponent has no Units (R403).

    /// The base pool: the Cost (1) traps of every set (R380); Classic #10, Classic+ #22 (#2179) and
    /// Stinkyscape+ #43 cost (2). Vainglorious #6, #114 and #115 since its release (R8144000).
    const TRAP_POOL: [&str; 28] = [
        "core-018",
        "core-041",
        "core-060",
        "core-071",
        "core-096",
        "classic-014",
        "classic-063",
        "meditative-064",
        "meditative-068",
        "stinkyscape-005",
        "stinkyscape-131",
        "stinkyscape-135",
        "stinkyscape-138",
        "stinkyscape-144",
        "traininggrounds-013",
        "traininggrounds-014",
        "traininggrounds-024",
        "stinkyscapeplus-031",
        "felinorsvshumans-056",
        "felinorsvshumans-117",
        "felinorsvshumans-124",
        "felinorsvshumans-129",
        "felinorsvshumans-133",
        "felinorsvshumans-136",
        "felinorsvshumans-142",
        "vainglorious-006",
        "vainglorious-114",
        "vainglorious-115",
    ];

    fn query_ids(args: Value) -> Vec<String> {
        crate::register_all();
        crate::query::query(&json_as::<CardQuery>(args)).iter().map(|def| def.id.clone()).collect()
    }

    /// `query_ids` as it is, not as the pool probe (#3117) rotates it.
    fn unshifted_query_ids(args: Value) -> Vec<String> {
        jackioh_engine::testkit::with_pool_shift(0, || query_ids(args))
    }

    /// The radiant face's pool: every trap of every set, Core #85 (Cost (2)) included.
    fn radiant_trap_pool() -> Vec<String> {
        query_ids(json!({ "type": TRAP_TYPES }))
    }

    /// R82: a free Spell kept unplayed so the turn never auto-ends.
    const ANCHOR: &str = "core-010"; // Rapid Replenish: a Spell, always an affordable play

    fn board(opts: Value) -> Scenario {
        crate::register_all();
        let mut opts = opts;
        let mut p1 = opts.get("p1").cloned().unwrap_or_else(|| json!({}));
        let mut hand = p1.get("hand").and_then(Value::as_array).cloned().unwrap_or_default();
        hand.push(json!(ANCHOR));
        p1["hand"] = Value::Array(hand);
        opts["p1"] = p1;
        scenario(opts)
    }

    const LANE: i32 = 3;

    fn backrow_ids(s: &Scenario) -> Vec<Option<String>> {
        (1..=5).map(|lane| s.backrow(P1, lane).map(|card| card.def_id)).collect()
    }

    fn in_pool(pool: &[&str], def_id: Option<&str>) -> bool {
        def_id.is_some_and(|id| pool.contains(&id))
    }

    mod zoomerbin_oomen {
        use super::*;

        // The pool (§5.1, R60)

        #[test]
        fn build_row_67_r380_the_base_pool_is_every_sets_cost_1_traps_and_the_radiant_pool_every_trap() {
            // #85 costs 3, so only the radiant query reaches it.
            assert_eq!(unshifted_query_ids(json!({ "type": TRAP_TYPES, "cost": 1 })), TRAP_POOL);
            let every_trap = unshifted_query_ids(json!({ "type": TRAP_TYPES }));
            for id in TRAP_POOL.iter().chain(["core-085"].iter()) {
                assert!(every_trap.iter().any(|entry| entry == id), "{id} in {every_trap:?}");
            }
            assert!(every_trap.iter().any(|id| id.starts_with("classic-")));
            assert!(every_trap.iter().all(|id| {
                crate::query::query(&json_as::<CardQuery>(json!({ "defId": id })))
                    .first()
                    .is_some_and(|def| def.type_.as_str().contains("Trap"))
            }));
        }

        #[test]
        fn r81_the_cry_asks_for_nothing_the_lane_is_the_units_own_not_a_declared_pick() {
            crate::register_all();
            let scripts = super::super::script();
            assert!(scripts.base.targets.is_empty());
            assert!(scripts.base.modes.is_empty());
            assert!(scripts.radiant.targets.is_empty());
            assert!(scripts.base.cry.is_some());
            assert!(scripts.radiant.cry.is_some());
        }

        // Base: the summon (§3.1, §3.2, R1, R33)

        #[test]
        fn s8_3_summons_a_trap_from_the_pool_into_the_units_own_lanes_backrow_zone() {
            let mut s = board(json!({ "p1": { "hand": [OOMEN] } }));
            s.play(OOMEN, json!({ "zone": LANE }));

            let trap = s.backrow(P1, LANE);
            assert!(trap.is_some());
            let def_id = trap.as_ref().map(|card| card.def_id.clone());
            assert!(in_pool(&TRAP_POOL, def_id.as_deref()));
            // §3.1: only that column, never the leftmost free zone (R64).
            assert_eq!(backrow_ids(&s), vec![None, None, def_id, None, None]);
        }

        #[test]
        fn s3_2_r33_the_trap_arrives_face_down_and_not_radiant_and_r1_leaves_it_unpaid() {
            let mut s = board(json!({ "p1": { "hand": [OOMEN] } }));
            s.play(OOMEN, json!({ "zone": LANE }));

            assert_ne!(s.backrow(P1, LANE).and_then(|card| card.face_up), Some(true));
            // The base face makes an ordinary trap (R275).
            assert_eq!(s.backrow(P1, LANE).map(|card| card.radiant), Some(false));
            // Only Oomen's own cost 1 was paid (R1, §6.3 Summon).
            s.expect_mana(P1, 3).expect_events(json!(["cardPlayed", "summoned", "summoned"]));
        }

        #[test]
        fn r60_the_seeded_pick_stays_inside_the_pool_and_reaches_every_member_of_it() {
            let mut seen: IndexSet<String> = IndexSet::new();
            // 300 seeds over 28: a member is missed by all about 1 time in 50,000.
            for seed in 0..300 {
                let mut s = board(json!({ "seed": format!("oomen-{seed}"), "p1": { "hand": [OOMEN] } }));
                s.play(OOMEN, json!({ "zone": LANE }));
                let trap = s.backrow(P1, LANE);
                assert!(trap.is_some());
                assert!(in_pool(&TRAP_POOL, trap.as_ref().map(|card| card.def_id.as_str())));
                if let Some(trap) = trap {
                    seen.insert(trap.def_id);
                }
            }
            let mut seen: Vec<String> = seen.into_iter().collect();
            seen.sort();
            let mut pool: Vec<String> = TRAP_POOL.iter().map(|id| id.to_string()).collect();
            pool.sort();
            assert_eq!(seen, pool);
        }

        #[test]
        fn r60_the_same_seed_gives_the_same_trap_the_pick_replays_s9_3() {
            let pick = || -> Option<String> {
                let mut s = board(json!({ "seed": "oomen-replay", "p1": { "hand": [OOMEN] } }));
                s.play(OOMEN, json!({ "zone": LANE }));
                s.backrow(P1, LANE).map(|card| card.def_id)
            };
            assert_eq!(pick(), pick());
        }

        // Base: the fizzle (R47, §8 Conventions)

        #[test]
        fn r47_an_occupied_backrow_zone_fizzles_the_summon_and_the_unit_still_enters() {
            let mut s = board(json!({ "p1": { "hand": [OOMEN], "backrow": [{ "def": MANA_WELL, "lane": LANE }] } }));
            s.play(OOMEN, json!({ "zone": LANE }));

            s.expect_in_zone(OOMEN, "field");
            assert_eq!(backrow_ids(&s), vec![None, None, Some(MANA_WELL.to_string()), None, None]);
        }

        #[test]
        fn r688_a_locked_backrow_zone_takes_the_summon_a_lock_refuses_only_plays_and_this_text_names_none() {
            let mut s = board(json!({ "p1": { "hand": [OOMEN] } }));
            // The harness cannot lock a zone, so §3.2's Lock flag is set directly.
            s.state_mut().players.p1.locks.backrow[(LANE - 1) as usize] = true;
            s.play(OOMEN, json!({ "zone": LANE }));

            s.expect_in_zone(OOMEN, "field");
            assert!(in_pool(&TRAP_POOL, s.backrow(P1, LANE).map(|card| card.def_id).as_deref()));
            assert_ne!(s.backrow(P1, LANE).and_then(|card| card.face_up), Some(true));
        }

        #[test]
        fn s3_1_lane_1_and_lane_5_are_read_as_the_units_own_column_too() {
            for lane in [1, 5] {
                let mut s = board(json!({ "p1": { "hand": [OOMEN] } }));
                s.play(OOMEN, json!({ "zone": lane }));
                assert!(s.backrow(P1, lane).is_some());
                assert!(in_pool(&TRAP_POOL, s.backrow(P1, lane).map(|card| card.def_id).as_deref()));
            }
        }

        #[test]
        fn s3_1_the_trap_never_lands_on_the_opponents_side_your_backrow_zone() {
            let mut s = board(json!({ "p1": { "hand": [OOMEN] } }));
            s.play(OOMEN, json!({ "zone": LANE }));
            let theirs: Vec<Option<CardInstance>> = (1..=5).map(|lane| s.backrow(P2, lane)).collect();
            assert_eq!(theirs, vec![None, None, None, None, None]);
        }

        // Radiant: "a random Radiant Trap" (§8 Conventions, R275)

        #[test]
        fn r275_the_radiant_face_is_2_4_and_summons_a_radiant_trap_into_its_own_lane_face_down() {
            let radiant_pool = radiant_trap_pool();
            let mut s = board(json!({ "p1": { "hand": [card_spec(OOMEN, true)] } }));
            s.play(OOMEN, json!({ "zone": LANE }));

            s.expect_stats(OOMEN, json!({ "attack": 2, "health": 4, "maxHealth": 4 }));
            let trap = s.backrow(P1, LANE);
            assert!(trap.is_some());
            let trap = trap.expect("a trap in lane 3");
            assert!(radiant_pool.contains(&trap.def_id));
            assert!(trap.radiant);
            assert_ne!(trap.face_up, Some(true));
            assert_eq!(backrow_ids(&s), vec![None, None, Some(trap.def_id.clone()), None, None]);
            s.expect_mana(P1, 3);
        }

        #[test]
        fn r33_r97_the_radiant_trap_is_hidden_from_the_opponent_face_and_all_its_controller_reads_it() {
            // The first seed whose Radiant trap stays set: Siphon Squad (R403) and a pool that grows with a
            // release (R8144000) can leave the zone empty, and an empty zone hides nothing.
            let (s, trap) = (0..jackioh_engine::config::SEED_SEARCH_BOUND)
                .find_map(|n| {
                    let seed = if n == 0 { "oomen-radiant-hidden".to_string() } else { format!("oomen-radiant-hidden-{n}") };
                    let mut s = board(json!({ "seed": seed, "p1": { "hand": [card_spec(OOMEN, true)] } }));
                    s.play(OOMEN, json!({ "zone": LANE }));
                    let trap = s.backrow(P1, LANE)?;
                    Some((s, trap))
                })
                .expect("a seed whose Radiant Oomen's trap stays set");
            let at = (LANE - 1) as usize;

            // The opponent is told the zone is occupied and what its back shows (R351), nothing more (§10.8).
            let theirs = s.view(P2);
            let shown_cost = js(&s.view(P1).you.backrow[at]).get("cost").cloned();
            let mut back = json!({ "faceDown": true });
            if let Some(cost) = shown_cost.filter(|cost| !cost.is_null()) {
                back["cost"] = cost;
            }
            assert_eq!(js(&theirs.opponent.backrow[at]), back);
            // Nowhere in their view is the card named or its face shown.
            let serialized = serde_json::to_string(&theirs).expect("a view serializes");
            assert!(!serialized.contains(&format!("\"{}\"", trap.id)));
            assert!(!serialized.contains(&format!("\"{}\"", trap.def_id)));

            let mine = js(&s.view(P1).you.backrow[at]);
            assert!(matches_object(
                &mine,
                &json!({ "faceDown": false, "defId": trap.def_id, "radiant": true })
            ));
        }

        #[test]
        fn s8_3_the_radiant_pool_drops_the_cost_clause_every_pick_is_a_trap_of_any_set_each_radiant() {
            let radiant_pool = radiant_trap_pool();
            let mut seen: IndexSet<String> = IndexSet::new();
            // 120 seeds over the 49 traps reach about 45 of them; the base pool holds 28 since Vainglorious
            // shipped (R8144000), so the 40 seeds that once cleared its 25 leave too little room.
            for seed in 0..120 {
                let mut s = board(json!({
                    "seed": format!("oomen-radiant-{seed}"),
                    "p1": { "hand": [card_spec(OOMEN, true)] }
                }));
                s.play(OOMEN, json!({ "zone": LANE }));
                // The pick is read off its `summoned` event: R403 makes Siphon Squad live once set, and with p2
                // holding no Units it Tributes at once.
                let picks: Vec<String> = s
                    .events()
                    .iter()
                    .map(js)
                    .filter(|event| event["type"] == "summoned" && event["row"] == "backrow")
                    .filter_map(|event| event["instanceId"].as_str().map(str::to_string))
                    .collect();
                assert_eq!(picks.len(), 1);
                let trap = s.card(picks.first().map(String::as_str).unwrap_or("")).clone();
                assert!(trap.radiant);
                assert!(radiant_pool.contains(&trap.def_id));
                if trap.def_id == SIPHON_SQUAD {
                    s.expect_in_zone(trap.id.as_str(), "graveyard");
                } else {
                    assert_eq!(s.backrow(P1, LANE).map(|card| card.id), Some(trap.id.clone()));
                }
                seen.insert(trap.def_id);
            }
            assert!(seen.iter().any(|id| !TRAP_POOL.contains(&id.as_str())));
            assert!(seen.len() > TRAP_POOL.len());
        }

        #[test]
        fn r47_the_radiant_face_fizzles_on_an_occupied_zone_and_the_unit_still_enters() {
            let mut s = board(json!({
                "p1": { "hand": [card_spec(OOMEN, true)], "backrow": [{ "def": MANA_WELL, "lane": LANE }] }
            }));
            s.play(OOMEN, json!({ "zone": LANE }));

            s.expect_in_zone(OOMEN, "field");
            assert_eq!(backrow_ids(&s), vec![None, None, Some(MANA_WELL.to_string()), None, None]);
            // The Field Spell already there is not made Radiant: the summon made nothing.
            assert_eq!(s.backrow(P1, LANE).map(|card| card.radiant), Some(false));
        }

        #[test]
        fn r688_the_radiant_face_summons_into_a_locked_zone_too_and_the_unit_still_enters() {
            let radiant_pool = radiant_trap_pool();
            let mut s = board(json!({ "p1": { "hand": [card_spec(OOMEN, true)] } }));
            s.state_mut().players.p1.locks.backrow[(LANE - 1) as usize] = true;
            s.play(OOMEN, json!({ "zone": LANE }));

            s.expect_in_zone(OOMEN, "field").expect_stats(OOMEN, json!({ "attack": 2, "health": 4 }));
            assert!(s.backrow(P1, LANE).is_some_and(|card| radiant_pool.contains(&card.def_id)));
        }
    }
}
