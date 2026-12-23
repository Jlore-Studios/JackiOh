//! SPEC §8.12 S+ #142 Call to Chaos (Mindustrial-Swarm Edition) (R28, R87, R423, R436, R3570000–R3570005,
//! R1420, R3535000, R380, R3536002, R3546000, R452, R1, R1882004, R2176001, R2657006, R767000, R3563000,
//! R4154300). Core #95's subsystem (`subsystems::call_to_chaos`) with this edition's table
//! (`CHAOS_MS_EFFECTS`): the roll, announcement (R436), chain cap (R28) and Radiant order (R423) are shared;
//! the face is passed explicitly. R3570000: "Refresh" is Replenish (§6.3, R364), Toxopid is S+ #121, a
//! Jlockeed pool takes Units (R3570003); R3570002 GIGA, R3570004 launch watch, R3570005 recursion never draws
//! this card; Golems R3570006. R7619004: since #7619 entry 2 adds random (2) Cost Units Buffed twice, where it
//! added Evolved Swarm cards (R3570001), which `script_before_7619` still rolls.
//! Numbers are catalog data read with `param`/`param_or`, cut by R3996200, R4154303 and R4783032, so older
//! replays read their own; a definition declaring neither `replenish` nor `toxopidCost` reads 4 and (0);
//! `script_before_5700` rolls the table before R5700056.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-142";

/// §8.12, R423: one of the ten; Radiant, three different ones in list order.
fn rolling(table: &'static [subsystems::ChaosEffectDef]) -> CardScripts {
    let face = |radiant: bool| Script {
        cry: Some(hook(move |_ctx| {
            vec![subsystems::call_to_chaos(subsystems::CallToChaosArgs {
                radiant: Some(radiant),
                table: Some(table),
            })]
        })),
        chaos_table: Some(table),
        ..Script::default()
    };
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

pub fn script() -> CardScripts {
    rolling(subsystems::CHAOS_MS_EFFECTS)
}

pub fn script_before_5700() -> CardScripts {
    rolling(subsystems::CHAOS_MS_EFFECTS_BEFORE_5700)
}

/// R767000, R7619004: replays before issue #7619, whose entry 2 added Evolved Swarm cards.
pub fn script_before_7619() -> CardScripts {
    rolling(subsystems::CHAOS_MS_EFFECTS_BEFORE_7619)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const VANILLA: &str = "core-008";
    const TOXOPID: &str = "stinkyscapeplus-121";
    const MINDUSTRIAL_GOLEM: &str = "stinkyscapeplus-142-1";
    const SWARM_GOLEM: &str = "stinkyscapeplus-142-2";
    const CRYSTAL: &str = "stinkyscape-132"; // Defensive Crystal: a Starship Piece

    const CALL_PRICE: i32 = 4;
    const SEED: &str = "chaos-mindustrial-swarm";
    /// How many cursors the sweeps of the table walk.
    const SWEEP: u32 = 800;
    /// How many games the pool sweeps play.
    const GAMES: u32 = 8;

    fn rolled_names(seed: &str, cursor: u32, radiant: bool) -> Vec<&'static str> {
        let mut rng = Rng::new(seed, cursor);
        subsystems::roll_chaos_effects(&mut rng, radiant, Some(subsystems::CHAOS_MS_EFFECTS))
            .iter()
            .map(|effect| effect.name)
            .collect()
    }

    fn cursor_in(seed: &str, name: &str) -> u32 {
        cursor_where(seed, |cursor| {
            rolled_names(seed, cursor, false).first() == Some(&name)
        })
    }

    fn label_of(name: &str) -> &'static str {
        subsystems::CHAOS_MS_EFFECTS
            .iter()
            .find(|entry| entry.name == name)
            .map(|entry| entry.label)
            .unwrap_or_else(|| panic!("no entry {name}"))
    }

    /// p1 holds this card, a spare Vanilla (which keeps §2.5's auto-end away) and `extra`, with 10 mana.
    fn side(radiant: bool, extra: Value) -> Value {
        let mut hand = vec![json!(card_spec(ID, radiant)), json!(VANILLA)];
        if let Value::Array(more) = extra {
            hand.extend(more);
        }
        json!({ "hand": hand, "library": filler(6), "mana": 10 })
    }

    fn chaos_in(seed: &str, cursor: u32, p1: Value, p2: Value) -> Scenario {
        let mut p2 = p2;
        if p2.get("library").is_none() {
            p2["library"] = filler(6);
        }
        let mut s = scenario(json!({ "seed": seed, "p1": p1, "p2": p2 }));
        s.state_mut().rng_cursor = cursor;
        s.play(ID, json!({}));
        s
    }

    fn chaos(entry: &str, p1: Value, p2: Value) -> Scenario {
        chaos_in(SEED, cursor_in(SEED, entry), p1, p2)
    }

    fn chaos_seeded(seed: &str, entry: &str) -> Scenario {
        chaos_in(
            seed,
            cursor_in(seed, entry),
            side(false, json!([])),
            json!({ "hand": [VANILLA] }),
        )
    }

    fn events_of(s: &Scenario, kind: &str) -> Vec<Value> {
        s.events()
            .iter()
            .filter(|event| event.event_type().as_str() == kind)
            .map(js)
            .collect()
    }

    fn added_to(s: &Scenario, player: PlayerId) -> Vec<CardInstance> {
        let ids: Vec<String> = events_of(s, "addedToHand")
            .iter()
            .filter_map(|event| event["instanceId"].as_str().map(str::to_string))
            .collect();
        s.hand(player)
            .into_iter()
            .filter(|card| ids.contains(&card.id))
            .collect()
    }

    fn cost_of(s: &Scenario, card: &CardInstance) -> i32 {
        jackioh_engine::mana::effective_cost(s.state(), card, Default::default())
    }

    /// R8851000: the three Great Paperclip Theories.
    fn is_paperclip(def_id: &str) -> bool {
        jackioh_engine::subsystems::CHAOS_MS_PAPERCLIPS.contains(&def_id)
    }

    fn has_tag(def_id: &str, tag: Tag) -> bool {
        card_def(def_id).tags.contains(&tag)
    }

    #[test]
    fn r436_r3570000_each_label_is_a_clause_of_both_printed_faces_in_order() {
        crate::register_all();
        let def = card_def(ID);
        for face in [FaceKind::Base, FaceKind::Radiant] {
            let text = fill_params(&def, face, None).to_lowercase();
            let mut from = 0;
            for entry in subsystems::CHAOS_MS_EFFECTS {
                let label = entry.label.to_lowercase();
                let at = text[from..].find(&label).map(|at| at + from);
                assert!(at.is_some(), "{:?}: {}", face, entry.label);
                from = at.unwrap_or(from) + label.len();
            }
        }
        assert_eq!(subsystems::CHAOS_MS_EFFECTS.len(), 10);
        assert_eq!(label_of("launchWatch"), subsystems::CHAOS_MS_LAUNCH_WATCH_LABEL);
    }

    /// R3996200, R4154303, R5700056: the cuts' counts, on both faces; the Toxic is unchanged.
    #[test]
    fn r3996200_r4154303_r5700056_the_nerfs_cut_the_counts_and_the_burn_and_leave_the_toxic() {
        crate::register_all();
        let def = card_def(ID);
        for (key, value) in [("card", 1), ("card2", 3), ("card3", 3), ("card4", 2), ("toxic", 3), ("burn", 1)] {
            let declared = def
                .params
                .as_ref()
                .and_then(|params| params.iter().find(|param| param.key == key))
                .unwrap_or_else(|| panic!("{key} is declared"));
            assert_eq!((declared.base, declared.radiant), (value, value), "{key}");
        }
    }

    /// R4783032: Terminus replenish 4 → 3 and Toxopid price (0) → (2), both faces.
    #[test]
    fn r4783032_the_terminus_replenish_is_3_and_the_toxopid_costs_2_on_both_faces() {
        crate::register_all();
        let def = card_def(ID);
        for (key, value) in [("replenish", 3), ("toxopidCost", 2)] {
            let declared = def
                .params
                .as_ref()
                .and_then(|params| params.iter().find(|param| param.key == key))
                .unwrap_or_else(|| panic!("{key} is declared"));
            assert_eq!((declared.base, declared.radiant), (value, value), "{key}");
        }
        assert_eq!(label_of("terminus"), "Add 2 random Terminus cards to your hand, replenish 3 mana");
        assert_eq!(label_of("toxopid"), "Add the Toxopid to your hand, it costs (2)");
    }

    #[test]
    fn r4783032_r2657006_a_definition_declaring_neither_number_replenishes_4_and_adds_the_toxopid_at_0() {
        crate::under_kept_as(
            ID,
            script(),
            |def| {
                def.params = def.params.take().map(|params| {
                    params
                        .into_iter()
                        .filter(|param| param.key != "replenish" && param.key != "toxopidCost")
                        .collect()
                });
            },
            || {
                let mut p1 = side(false, json!([]));
                p1["mana"] = json!(CALL_PRICE);
                let s = chaos("terminus", p1, json!({ "hand": [VANILLA] }));
                let mana = &s.state().players.p1.mana;
                assert_eq!(mana.current, CHAOS_MS_TERMINUS_REPLENISH.min(mana.max));
                assert_eq!(CHAOS_MS_TERMINUS_REPLENISH, 4);

                let s = chaos("toxopid", side(false, json!([])), json!({ "hand": [VANILLA] }));
                let toxopid = added_to(&s, P1)
                    .into_iter()
                    .find(|card| card.def_id == TOXOPID)
                    .expect("the Toxopid");
                assert_eq!(toxopid.cost_override, Some(CHAOS_MS_CARD_COST));
                assert_eq!(cost_of(&s, &toxopid), 0);
            },
        );
    }

    #[test]
    fn r767000_r5700056_the_kept_script_rolls_the_table_before_5700_its_giga_units_of_any_cost() {
        let labels = |table: &[subsystems::ChaosEffectDef]| -> Vec<&str> { table.iter().map(|entry| entry.label).collect() };
        let (kept, now) = (labels(subsystems::CHAOS_MS_EFFECTS_BEFORE_5700), labels(subsystems::CHAOS_MS_EFFECTS));
        assert_eq!(kept[..3], ["Add 2 random Paperclip cards to your hand, they cost (0), replenish 2 mana", "Add 2 random Evolved Swarm cards to your hand, they cost (0)", "Summon two random Radiant Units, make them GIGA"]);
        assert_eq!(kept[3..], now[3..]);
        crate::under_kept(ID, script_before_5700(), || {
            let cheap = (0..GAMES * 4).any(|n| {
                let s = chaos_seeded(&format!("{SEED}-giga-{n}"), "giga");
                assert_eq!(events_of(&s, "chaosRolled")[0]["effects"], json!([kept[2]]));
                s.unit(P1, 1).is_some_and(|unit| catalog::query_cost(&card_def(&unit.def_id)) < CHAOS_MS_GIGA_MIN_COST)
            });
            assert!(cheap, "some GIGA Unit costs less than (3)");
        });
    }

    #[test]
    fn each_of_the_ten_entries_is_rolled_over_the_seeds() {
        let mut seen: Vec<&str> = Vec::new();
        for cursor in 0..SWEEP {
            seen.extend(rolled_names(SEED, cursor, false));
        }
        for entry in subsystems::CHAOS_MS_EFFECTS {
            assert!(seen.contains(&entry.name), "{} never rolled", entry.name);
        }
    }

    #[test]
    fn r3570000_the_card_is_of_the_shipped_stinkyscape_plus_set() {
        crate::register_all();
        let def = card_def(ID);
        assert_eq!(def.set, SetName::StinkyscapePlus);
        assert!(set_ships(def.set));
    }

    mod base {
        use super::*;

        #[test]
        fn r436_both_players_read_the_rolled_clause() {
            let mut s = chaos("golems", side(false, json!([])), json!({ "hand": [VANILLA] }));
            for viewer in [P1, P2] {
                let rolled: Vec<Value> = s
                    .view(viewer)
                    .events
                    .iter()
                    .filter(|event| event.event_type().as_str() == "chaosRolled")
                    .map(js)
                    .collect();
                assert_eq!(rolled.len(), 1);
                assert_eq!(rolled[0]["effects"], json!([label_of("golems")]));
            }
            s.expect_in_zone(ID, "graveyard");
        }

        #[test]
        fn r3570000_r5700056_entry_paperclips_adds_one_paperclip_card_at_zero_then_replenishes_two() {
            assert_eq!((CHAOS_MS_CARD_COST, CHAOS_MS_PAPERCLIP_REPLENISH), (0, 2));
            let mut p1 = side(false, json!([]));
            p1["mana"] = json!(CALL_PRICE);
            let s = chaos("paperclips", p1, json!({ "hand": [VANILLA] }));
            let added = added_to(&s, P1);
            assert_eq!(added.len(), 1);
            for card in &added {
                assert!(is_paperclip(&card.def_id), "{}", card.def_id);
                assert_eq!(card.cost_override, Some(0));
                assert_eq!(cost_of(&s, card), 0);
            }
            // All of it spent on this card, then Replenish 2 gives back up to 2, never past max (R364).
            let mana = &s.state().players.p1.mana;
            assert_eq!(mana.current, CHAOS_MS_PAPERCLIP_REPLENISH.min(mana.max));
            assert!(
                mana.max >= CHAOS_MS_PAPERCLIP_REPLENISH,
                "the board's max lets 2 come back"
            );
        }

        #[test]
        fn r3570000_the_replenish_is_given_though_a_full_hand_burns_the_cards() {
            let mut p1 = side(false, json!([]));
            p1["mana"] = json!(CALL_PRICE);
            let Value::Array(hand) = &mut p1["hand"] else {
                panic!("a hand");
            };
            while (hand.len() as i32) <= HAND_CAP {
                hand.push(json!(VANILLA));
            }
            let s = chaos("paperclips", p1, json!({ "hand": [VANILLA] }));
            assert!(added_to(&s, P1).is_empty(), "the hand the Call leaves full burned it");
            let mana = &s.state().players.p1.mana;
            assert_eq!(mana.current, CHAOS_MS_PAPERCLIP_REPLENISH.min(mana.max));
        }

        fn upgrades_of(s: &Scenario, instance_id: &str) -> usize {
            events_of(s, "upgraded")
                .iter()
                .filter(|event| event["instanceId"] == json!(instance_id))
                .count()
        }

        #[test]
        fn r7619004_entry_units_adds_three_two_cost_units_at_zero_each_buffed_twice() {
            assert_eq!(label_of("units"), "Add 3 random (2) Cost Units to your hand, Buff them twice, they cost (0)");
            for n in 0..GAMES {
                let s = chaos_seeded(&format!("{SEED}-units-{n}"), "units");
                let added = added_to(&s, P1);
                assert_eq!(added.len(), 3);
                for card in &added {
                    let def = card_def(&card.def_id);
                    assert!(def.type_ == CardType::Unit && !def.token, "{}", def.id);
                    assert_eq!(catalog::query_cost(&def), CHAOS_MS_UNIT_PRINTED_COST, "{}", def.id);
                    assert_eq!(card.cost_override, Some(CHAOS_MS_CARD_COST));
                    assert_eq!(cost_of(&s, card), 0);
                    assert_eq!(upgrades_of(&s, &card.id), CHAOS_MS_UNIT_BUFFS as usize, "{}", def.id);
                }
            }
        }

        #[test]
        fn r7619004_a_unit_burned_by_a_full_hand_is_never_buffed() {
            let mut p1 = side(false, json!([]));
            p1["hand"] = json!([card_spec(ID, false)]);
            for _ in 0..HAND_CAP - 1 {
                p1["hand"].as_array_mut().expect("a hand").push(json!(VANILLA));
            }
            let s = chaos("units", p1, json!({ "hand": [VANILLA] }));
            // The Call leaves one place; the first Unit takes it and the other two burn.
            assert_eq!(added_to(&s, P1).len(), 1);
            assert_eq!(events_of(&s, "upgraded").len(), CHAOS_MS_UNIT_BUFFS as usize);
        }

        #[test]
        fn r3570001_r7619004_the_kept_table_before_7619_still_rolls_its_evolved_swarm_cards() {
            let labels = |table: &[subsystems::ChaosEffectDef]| -> Vec<&str> { table.iter().map(|entry| entry.label).collect() };
            let (kept, now) = (labels(subsystems::CHAOS_MS_EFFECTS_BEFORE_7619), labels(subsystems::CHAOS_MS_EFFECTS));
            assert_eq!(kept[1], "Add 3 random Evolved Swarm cards to your hand, they cost (0)");
            // R8851001: the same entry, its cards named in words since issue #8851.
            assert_eq!(kept[0].replace("Paperclip card", "Great Paperclip Theory card"), now[0]);
            assert_eq!(kept[2..], now[2..]);
            crate::under_kept(ID, script_before_7619(), || {
                // The entry keeps its place, so the cursor that rolls "units" now rolls "swarm" in the kept table.
                let s = chaos_seeded(&format!("{SEED}-kept"), "units");
                assert_eq!(events_of(&s, "chaosRolled")[0]["effects"], json!([kept[1]]));
                // No card of the catalog carries the Swarm tag any more (R7619004): nothing to add.
                assert!(events_of(&s, "upgraded").is_empty());
            });
        }

        #[test]
        fn r3563000_the_units_are_unique_within_the_effect_while_the_rule_holds() {
            with_unique_draws(true, || {
                let s = chaos_seeded(&format!("{SEED}-unique"), "units");
                let mut ids: Vec<String> = added_to(&s, P1).into_iter().map(|card| card.def_id).collect();
                assert_eq!(ids.len(), 3);
                ids.sort();
                ids.dedup();
                assert_eq!(ids.len(), 3, "E9: three different cards");
            });
        }

        #[test]
        fn r3570002_r5700056_entry_giga_summons_two_radiant_giga_units_of_3_or_more() {
            assert_eq!((CHAOS_MS_GIGA_UNITS, CHAOS_MS_GIGA_MIN_COST), (2, 3));
            for n in 0..GAMES {
                let s = chaos_seeded(&format!("{SEED}-giga-{n}"), "giga");
                // Each takes the leftmost four-zone fit (R3546000): lanes 1 and 3.
                let first = s.unit(P1, 1).expect("the first lands in lane 1");
                let second = s.unit(P1, 3).expect("the second lands in lane 3");
                assert!(s.unit(P1, 2).is_none() && s.unit(P1, 4).is_none());
                for card in [&first, &second] {
                    assert!(card.radiant, "{}", card.def_id);
                    assert_eq!(card.giga, Some(true), "{}", card.def_id);
                    let def = card_def(&card.def_id);
                    assert_eq!(def.type_, CardType::Unit);
                    assert!(catalog::query_cost(&def) >= CHAOS_MS_GIGA_MIN_COST, "{}", def.id);
                    // R380: a pool that names no set draws the sets that ship.
                    assert!(set_ships(def.set), "{}", def.id);
                }
            }
        }

        #[test]
        fn r3570002_with_no_four_zone_fit_entry_giga_summons_nothing() {
            let mut p1 = side(false, json!([]));
            p1["field"] = json!([{ "def": VANILLA, "lane": 2 }, { "def": VANILLA, "lane": 4 }]);
            let s = chaos("giga", p1, json!({ "hand": [VANILLA] }));
            assert!(events_of(&s, "summoned").is_empty());
        }

        #[test]
        fn r3570003_r4154303_entry_jlockeed_summons_its_permanents_and_casts_its_spells_three_of_them() {
            crate::register_all();
            let (mut summons, mut casts) = (0, 0);
            for n in 0..GAMES {
                let s = chaos_seeded(&format!("{SEED}-jlockeed-{n}"), "jlockeed");
                let mut generated = 0;
                for event in events_of(&s, "summoned") {
                    let def_id = event["defId"].as_str().unwrap_or("");
                    if has_tag(def_id, Tag::Jlockeed) {
                        // A permanent is summoned, never played, so it fires no Cry (R1).
                        assert!(
                            !events_of(&s, "cardPlayed")
                                .iter()
                                .any(|played| played["defId"] == event["defId"]
                                    && card_def(def_id).type_ != CardType::Spell),
                            "{def_id} was cast"
                        );
                        generated += 1;
                        summons += 1;
                    }
                }
                for event in events_of(&s, "cardPlayed") {
                    let def_id = event["defId"].as_str().unwrap_or("");
                    if def_id == ID {
                        continue;
                    }
                    if has_tag(def_id, Tag::Jlockeed) && card_def(def_id).type_ == CardType::Spell {
                        generated += 1;
                        casts += 1;
                    }
                }
                assert!(generated >= 3, "game {n}: three picks, {generated} made");
            }
            assert!(summons > 0 && casts > 0, "{summons} summoned, {casts} cast");
        }

        /// R4783032: the replenish is the declared `replenish`.
        #[test]
        fn r3570000_r4154303_r4783032_entry_terminus_adds_two_terminus_cards_then_replenishes_three() {
            const REPLENISH: i32 = 3;
            let mut tokens = 0;
            for n in 0..GAMES {
                let mut p1 = side(false, json!([]));
                p1["mana"] = json!(CALL_PRICE);
                let mut s = scenario(json!({
                    "seed": format!("{SEED}-terminus-{n}"),
                    "p1": p1,
                    "p2": { "hand": [VANILLA], "library": filler(6) },
                }));
                s.state_mut().rng_cursor = cursor_in(&format!("{SEED}-terminus-{n}"), "terminus");
                s.play(ID, json!({}));
                let added = added_to(&s, P1);
                assert_eq!(added.len(), 2);
                for card in &added {
                    let def = card_def(&card.def_id);
                    assert!(def.tags.contains(&Tag::Terminus), "{}", def.id);
                    assert_eq!(card.cost_override, None, "the card prints no (0) here");
                    tokens += usize::from(def.token);
                }
                let mana = &s.state().players.p1.mana;
                assert_eq!(mana.current, REPLENISH.min(mana.max));
                assert!(mana.max >= REPLENISH, "the board's max lets 3 come back");
            }
            assert!(tokens > 0, "R3570000: the Terminus pool takes tokens");
        }

        /// R4783032: the Toxopid's price is the declared `toxopidCost`.
        #[test]
        fn r3570000_r4154300_r4783032_entry_toxopid_adds_the_toxopid_at_2_and_nothing_else() {
            const PRICE: i32 = 2;
            let s = chaos("toxopid", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let added = added_to(&s, P1);
            let toxopids: Vec<&CardInstance> = added.iter().filter(|card| card.def_id == TOXOPID).collect();
            assert_eq!(toxopids.len(), 1);
            assert_eq!(toxopids[0].cost_override, Some(PRICE));
            assert_eq!(cost_of(&s, toxopids[0]), PRICE);
            // No Crawler on its first hand arrival (R4154300; R3560000 before v0.6.6h).
            let others: Vec<&CardInstance> = added.iter().filter(|card| card.def_id != TOXOPID).collect();
            assert!(others.is_empty(), "{others:?}");
        }

        #[test]
        fn r3570000_r4154303_entry_afflict_gives_every_enemy_and_their_hero_toxic_three_and_burn_one() {
            let mut p1 = side(false, json!([]));
            p1["field"] = json!([{ "def": "stand-in (1) 9/9", "lane": 1 }]);
            let s = chaos(
                "afflict",
                p1,
                json!({
                    "hand": [VANILLA],
                    "field": [{ "def": "stand-in (1) 9/9", "lane": 1 }, { "def": "stand-in (1) 9/9", "lane": 3 }],
                }),
            );
            for lane in [1, 3] {
                let enemy = s.unit_at(P2, lane);
                assert_eq!(jackioh_engine::afflictions::toxic_on(&enemy), 3, "lane {lane}");
                assert_eq!(jackioh_engine::afflictions::burn_on(&enemy), 1, "lane {lane}");
            }
            assert_eq!(jackioh_engine::afflictions::hero_toxic_of(s.state(), P2), 3);
            assert_eq!(jackioh_engine::afflictions::hero_burn_of(s.state(), P2), 1);
            // Its caster's side is untouched.
            let own = s.unit_at(P1, 1);
            assert_eq!(jackioh_engine::afflictions::toxic_on(&own), 0);
            assert_eq!(jackioh_engine::afflictions::burn_on(&own), 0);
            assert_eq!(jackioh_engine::afflictions::hero_toxic_of(s.state(), P1), 0);
            assert_eq!(jackioh_engine::afflictions::hero_burn_of(s.state(), P1), 0);
        }

        #[test]
        fn r3570004_entry_launch_watch_badges_its_caster_and_answers_a_launch() {
            let seed = format!("{SEED}-watch");
            let (mut s, ship) = built_starship(
                &seed,
                json!([{ "def": CRYSTAL, "lane": 1 }]),
                json!({ "hand": [ID], "field": [{ "def": VANILLA, "lane": 3 }] }),
                json!({}),
            );
            s.state_mut().rng_cursor = cursor_in(&seed, "launchWatch");
            s.state_mut().players.p1.mana.current = 10;
            s.play(ID, json!({}));
            // The caster's badge reads the clause as printed (R169); the other seat reads it too.
            for viewer in [P1, P2] {
                let view = s.view(viewer);
                let mods = if viewer == P1 {
                    &view.you.modifiers
                } else {
                    &view.opponent.modifiers
                };
                assert!(
                    mods.iter()
                        .any(|badge| badge.label == subsystems::CHAOS_MS_LAUNCH_WATCH_LABEL),
                    "{viewer:?}"
                );
            }
            assert_eq!(subsystems::launch_watches_held(s.state(), P1), 1);
            let before = s.events().len();
            s.state_mut().players.p1.mana.current = 10;
            launch_starship(&mut s, &ship);
            let after: Vec<Value> = s.events()[before..].iter().map(js).collect();
            let launched = after
                .iter()
                .position(|event| event["type"] == "starshipLaunched")
                .expect("the Starship launched");
            // After the launch: a Call to Chaos cast (a play of a card with the tag), and a (2) cost Weapon summoned.
            let cast = after[launched..]
                .iter()
                .position(|event| {
                    event["type"] == "cardPlayed"
                        && has_tag(event["defId"].as_str().unwrap_or(""), Tag::CallToChaos)
                })
                .expect("a Call to Chaos was cast");
            assert!(cast > 0);
            let weapon = after[launched..].iter().find(|event| {
                event["type"] == "summoned" && {
                    let def_id = event["defId"].as_str().unwrap_or("");
                    has_tag(def_id, Tag::Weapon)
                        && card_def(def_id).cost == CardCost::Fixed(CHAOS_MS_WEAPON_COST)
                }
            });
            assert!(weapon.is_some(), "a (2) cost Weapon was summoned");
            let answers = subsystems::launch_watch_answers_this_turn(s.state(), P1);
            assert!(answers >= 1, "the watch counted its answer");
            assert_eq!(subsystems::launch_watch_answers_this_turn(s.state(), P2), 0);
        }

        #[test]
        fn r3570000_entry_golems_summons_both_golems() {
            let s = chaos("golems", side(false, json!([])), json!({ "hand": [VANILLA] }));
            assert_eq!(s.unit_at(P1, 1).def_id, MINDUSTRIAL_GOLEM);
            assert_eq!(s.unit_at(P1, 2).def_id, SWARM_GOLEM);
            assert!(!s.unit_at(P1, 1).radiant && !s.unit_at(P1, 2).radiant);
        }

        /// R3570005: the tenth entry's own pick never draws this card; no other edition runs here.
        #[test]
        fn r3570005_entry_recast_never_casts_this_edition() {
            crate::register_all();
            let pool: Vec<String> = catalog::query(&json_as(json!({ "tags": ["Call to Chaos"] })))
                .iter()
                .map(|def| def.id.clone())
                .collect();
            assert!(
                pool.iter().any(|id| id == ID),
                "the pool holds this edition"
            );
            assert!(pool.len() > 2, "{pool:?}");

            let saved = jackioh_engine::scripts::registered_scripts();
            let mut scripts = saved.clone();
            for edition in pool.iter().filter(|edition| edition.as_str() != ID) {
                scripts.insert(edition.clone(), CardScripts::default());
            }
            jackioh_engine::testkit::register_scripts(scripts);
            struct Restore(Option<IndexMap<String, CardScripts>>);
            impl Drop for Restore {
                fn drop(&mut self) {
                    if let Some(saved) = self.0.take() {
                        jackioh_engine::testkit::register_scripts(saved);
                    }
                }
            }
            let _restore = Restore(Some(saved));

            let mut plays = 0;
            for cursor in (0..SWEEP).filter(|at| rolled_names(SEED, *at, false).first() == Some(&"recast")) {
                let s = chaos_in(SEED, cursor, side(false, json!([])), json!({ "hand": [VANILLA] }));
                let played: Vec<Value> = events_of(&s, "cardPlayed").into_iter().skip(1).collect();
                assert!(!played.is_empty(), "cursor {cursor}: the recast cast a card");
                assert_ne!(played[0]["defId"], json!(ID), "cursor {cursor}");
                plays += 1;
                if plays >= 60 {
                    break;
                }
            }
            assert_eq!(plays, 60);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r423_the_radiant_face_rolls_three_different_entries_in_list_order() {
            let cursor = cursor_where(SEED, |at| {
                rolled_names(SEED, at, true) == ["paperclips", "toxopid", "golems"]
            });
            let s = chaos_in(SEED, cursor, side(true, json!([])), json!({ "hand": [VANILLA] }));
            assert_eq!(
                events_of(&s, "chaosRolled")[0]["effects"],
                json!([label_of("paperclips"), label_of("toxopid"), label_of("golems")])
            );
            let added = added_to(&s, P1);
            assert_eq!(
                added
                    .iter()
                    .filter(|card| is_paperclip(&card.def_id))
                    .count(),
                1
            );
            assert_eq!(added.iter().filter(|card| card.def_id == TOXOPID).count(), 1);
            assert_eq!(s.unit_at(P1, 1).def_id, MINDUSTRIAL_GOLEM);
            assert_eq!(s.unit_at(P1, 2).def_id, SWARM_GOLEM);
            let order: Vec<&str> = subsystems::CHAOS_MS_EFFECTS
                .iter()
                .map(|entry| entry.name)
                .collect();
            for at in 0..SWEEP {
                let names = rolled_names(SEED, at, true);
                assert_eq!(names.len(), 3);
                let places: Vec<usize> = names
                    .iter()
                    .map(|name| order.iter().position(|each| each == name).unwrap_or(usize::MAX))
                    .collect();
                assert!(places.windows(2).all(|pair| pair[0] < pair[1]), "{names:?}");
            }
        }

        #[test]
        fn r5700056_r7619004_the_radiant_face_s_changed_entries_add_one_paperclip_three_units_and_giga_units_of_3_or_more() {
            let cursor = cursor_where(SEED, |at| rolled_names(SEED, at, true)[..3] == ["paperclips", "units", "giga"]);
            let s = chaos_in(SEED, cursor, side(true, json!([])), json!({ "hand": [VANILLA] }));
            let added = added_to(&s, P1);
            assert_eq!(added.iter().filter(|card| is_paperclip(&card.def_id)).count(), 1);
            let units = added.iter().filter(|card| catalog::query_cost(&card_def(&card.def_id)) == CHAOS_MS_UNIT_PRINTED_COST && card_def(&card.def_id).type_ == CardType::Unit);
            assert_eq!(units.count(), 3);
            for lane in [1, 3] {
                let unit = s.unit(P1, lane).expect("a GIGA Unit");
                assert!(unit.radiant && unit.giga == Some(true));
                assert!(catalog::query_cost(&card_def(&unit.def_id)) >= CHAOS_MS_GIGA_MIN_COST);
            }
        }

        /// The most actions one play's prompts may take before the test gives up on it.
        const ANSWER_BOUND: usize = 200;
        /// How many seeded Radiant plays the loop sweep makes.
        const LOOP_GAMES: u32 = 20;

        #[test]
        fn r28_many_seeds_end_every_play_within_the_caps() {
            for n in 0..LOOP_GAMES {
                let mut s = scenario(json!({
                    "seed": format!("{SEED}-loops-{n}"),
                    "p1": side(true, json!([])),
                    "p2": { "hand": [VANILLA], "library": filler(6) },
                }));
                s.play(ID, json!({}));
                for _ in 0..ANSWER_BOUND {
                    let Some(pending) = s.state().pending.clone() else {
                        break;
                    };
                    if s.state().result.is_some() {
                        break;
                    }
                    let action = legal_actions(s.state(), pending.player_id)
                        .into_iter()
                        .next()
                        .expect("a prompt always has an answer");
                    s.act(action, pending.player_id, "answer the prompt");
                }
                assert!(
                    s.state().pending.is_none() || s.state().result.is_some(),
                    "seed {n}: the play completes"
                );
            }
        }
    }
}
