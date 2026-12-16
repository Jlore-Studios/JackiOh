//! SPEC §8.10 Stinkyscape 150 Call to Chaos (Stinky Edition) (R28, R87, R423, R436, R1882001–R1882004, R1023,
//! R64, R5700057, R3563000, R1422, R1420, R673, R4845000, R364, R1882002, R20, R1882003, R129, R1080, R963,
//! R1241, R2176001, R452, R767000, R1748003, R4599000). Core #95's subsystem (`subsystems::call_to_chaos`)
//! with this edition's table (`CHAOS_STINKY_EFFECTS`, `subsystems/call_to_chaos_stinky.rs`): the roll, the
//! announcement both players read (R436), the chain cap counting casts of every edition (R28) and the
//! Radiant's resolution order (R423) are shared by every edition. The face is passed explicitly, as C+ #73's
//! file does.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-150";

/// R423: one of the ten; Radiant, three different ones in list order.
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
    rolling(subsystems::CHAOS_STINKY_EFFECTS)
}

pub fn script_before_5700() -> CardScripts {
    rolling(subsystems::CHAOS_STINKY_EFFECTS_BEFORE_5700)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    /// The shipped Call to Chaos pool (R380, R1420); the Training Grounds #39 joins it (R2200004).
    const SHIPPED_EDITIONS: [&str; 6] = [
        "core-095",
        "classicplus-073",
        "meditative-095",
        "stinkyscape-150",
        "stinkyscape-151",
        "traininggrounds-039",
    ];
    /// S #159 and S #95, the first entry's Factions.
    const ETHICS: &str = "stinkyscape-159";
    const VANGUARD: &str = "stinkyscape-095";
    const DANDY_LAD: &str = "stinkyscape-113";
    const ARCTIC_CITADEL: &str = "stinkyscape-114";
    const GOLEM: &str = "stinkyscape-150-1";
    const QUEST_FIELD_SPELLS: [&str; 9] = [
        "classic-090",
        "stinkyscape-007",
        "stinkyscape-112",
        "stinkyscape-148",
        "vainglorious-096",
        "vainglorious-121",
        "vainglorious-199",
        "vainglorious-200",
        "vainglorious-215",
    ];
    /// S #87 Siva 1, an Acclaimed Unit.
    const SIVA: &str = "stinkyscape-087";
    const VANILLA: &str = "core-008";
    const BEAR: &str = "core-060";

    const SEED: &str = "chaos-stinky";
    const SWEEP: u32 = 800;
    const GAMES: u32 = 40;

    fn rolled_names(seed: &str, cursor: u32, radiant: bool) -> Vec<&'static str> {
        let mut rng = Rng::new(seed, cursor);
        subsystems::roll_chaos_effects(&mut rng, radiant, Some(subsystems::CHAOS_STINKY_EFFECTS))
            .iter()
            .map(|effect| effect.name)
            .collect()
    }

    fn cursor_in(seed: &str, name: &str) -> u32 {
        cursor_where(seed, |cursor| rolled_names(seed, cursor, false).first() == Some(&name))
    }

    fn label_of(name: &str) -> &'static str {
        subsystems::CHAOS_STINKY_EFFECTS
            .iter()
            .find(|entry| entry.name == name)
            .map(|entry| entry.label)
            .unwrap_or_else(|| panic!("no entry {name}"))
    }

    /// p1 holds this card, a spare Vanilla (keeps §2.5's auto-end away) and `extra`, with 10 mana.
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

    // Unlike Scenario::events_of: the events as JSON, not typed.
    fn events_of(s: &Scenario, kind: &str) -> Vec<Value> {
        s.events()
            .iter()
            .filter(|event| event.event_type().as_str() == kind)
            .map(js)
            .collect()
    }

    fn last_of(s: &Scenario, kind: &str) -> Vec<Value> {
        s.last_events()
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

    fn casts(s: &Scenario) -> Vec<(String, String)> {
        last_of(s, "cardPlayed")
            .iter()
            .map(|event| {
                (
                    event["player"].as_str().unwrap_or("").to_string(),
                    event["defId"].as_str().unwrap_or("").to_string(),
                )
            })
            .collect()
    }

    fn assert_lad_and_citadel(s: &Scenario) {
        let lad = s.unit(P1, 1).expect("the Lad");
        assert!(lad.def_id == DANDY_LAD && !lad.radiant);
        let citadel = added_to(s, P1).into_iter().find(|card| card.def_id == ARCTIC_CITADEL).expect("the Citadel");
        assert_eq!((citadel.cost_override, cost_of(s, &citadel)), (None, 4));
    }

    fn five_humans(s: &Scenario) -> bool {
        (1..=5).all(|lane| {
            s.unit(P1, lane).is_some_and(|unit| {
                let def = crate::card_def(&unit.def_id);
                def.tags.contains(&Tag::Human) && def.set == SetName::Stinkyscape && def.type_ == CardType::Unit && !def.token
            })
        })
    }

    #[test]
    fn r767000_r5700057_the_kept_script_adds_both_at_zero_and_an_enemy_acclaimed_death_casts_for_its_controller() {
        crate::under_kept(ID, script_before_5700(), || {
            let s = chaos("dandy", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let ids: Vec<String> = added_to(&s, P1).iter().map(|card| card.def_id.clone()).collect();
            assert_eq!(ids, vec![DANDY_LAD, ARCTIC_CITADEL]);
            assert!(added_to(&s, P1).iter().all(|card| cost_of(&s, card) == CHAOS_STINKYSCAPE_COST));
            let mut p1 = side(false, json!([]));
            p1["field"] = json!([{ "def": MENACE, "lane": 1 }]);
            let mut s = chaos("deathWatch", p1, json!({ "hand": [VANILLA], "field": [{ "def": SIVA, "lane": 1 }] }));
            assert!(s.unit(P1, 2).is_none(), "no Siva 1 summoned");
            let mine = s.unit(P1, 1).expect("p1's Menace").id.clone();
            let prey = s.unit(P2, 1).expect("p2's Siva").id.clone();
            s.attack(mine, prey);
            assert_eq!(casts(&s).first().map(|cast| cast.0.as_str()), Some("p2"));
        });
    }

    #[test]
    fn r436_each_entry_s_label_is_a_clause_of_the_card_s_printed_list_in_the_printed_order() {
        crate::register_all();
        let def = crate::card_def(ID);
        for text in [def.base.text.to_lowercase(), def.radiant.text.to_lowercase()] {
            let mut from = 0;
            for entry in subsystems::CHAOS_STINKY_EFFECTS {
                let label = entry.label.to_lowercase();
                let at = text[from..].find(&label).map(|at| at + from);
                assert!(at.is_some(), "{}", entry.label);
                from = at.unwrap_or(from) + label.len();
            }
        }
        assert_eq!(subsystems::CHAOS_STINKY_EFFECTS.len(), 10);
    }

    #[test]
    fn each_of_the_ten_entries_is_rolled_over_the_seeds() {
        let mut seen: Vec<&str> = Vec::new();
        for cursor in 0..SWEEP {
            seen.extend(rolled_names(SEED, cursor, false));
        }
        for entry in subsystems::CHAOS_STINKY_EFFECTS {
            assert!(seen.contains(&entry.name), "{} never rolled", entry.name);
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r436_both_players_read_the_rolled_clause_before_it_resolves() {
            let mut s = chaos("golem", side(false, json!([])), json!({ "hand": [VANILLA] }));
            for viewer in [P1, P2] {
                let rolled: Vec<Value> = s
                    .view(viewer)
                    .events
                    .iter()
                    .filter(|event| event.event_type().as_str() == "chaosRolled")
                    .map(js)
                    .collect();
                assert_eq!(rolled.len(), 1);
                assert_eq!(rolled[0]["defId"], json!(ID));
                assert_eq!(rolled[0]["effects"], json!([label_of("golem")]));
            }
            let types: Vec<&str> = s.events().iter().map(|event| event.event_type().as_str()).collect();
            let rolled = types.iter().position(|kind| *kind == "chaosRolled");
            let summoned = types.iter().position(|kind| *kind == "summoned");
            assert!(rolled < summoned);
            s.expect_in_zone(ID, "graveyard");
        }

        #[test]
        fn entry_ethics_adds_a_radiant_faction_ethics_and_a_radiant_faction_vanguard_coalition() {
            let s = chaos("ethics", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let added = added_to(&s, P1);
            let ids: Vec<&str> = added.iter().map(|card| card.def_id.as_str()).collect();
            assert_eq!(ids, vec![ETHICS, VANGUARD]);
            for card in &added {
                assert!(card.radiant);
                assert_eq!(card.cost_override, None);
            }
        }

        #[test]
        fn r5700057_entry_dandy_summons_a_very_dandy_lad_and_adds_an_arctic_citadel_at_its_printed_cost() {
            let s = chaos("dandy", side(false, json!([])), json!({ "hand": [VANILLA] }));
            assert_lad_and_citadel(&s);
        }

        #[test]
        fn r1882001_entry_quests_summons_three_quest_or_wincon_field_spells_into_the_backrow() {
            let s = chaos("quests", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let summoned: Vec<String> = (1..=5)
                .filter_map(|lane| s.backrow(P1, lane))
                .map(|card| card.def_id)
                .collect();
            assert_eq!(summoned.len() as i32, CHAOS_STINKY_FIELD_SPELLS);
            for def_id in &summoned {
                assert!(QUEST_FIELD_SPELLS.contains(&def_id.as_str()), "{def_id}");
            }
        }

        #[test]
        fn r1882001_the_pool_holds_every_set_s_quest_field_spells_and_no_spell() {
            let mut seen: Vec<String> = Vec::new();
            for n in 0..GAMES {
                let seed = format!("{SEED}-quests-{n}");
                let s = chaos_in(
                    &seed,
                    cursor_in(&seed, "quests"),
                    side(false, json!([])),
                    json!({ "hand": [VANILLA] }),
                );
                seen.extend((1..=5).filter_map(|lane| s.backrow(P1, lane)).map(|card| card.def_id));
            }
            for def_id in QUEST_FIELD_SPELLS {
                assert!(seen.iter().any(|id| id == def_id), "{def_id} never summoned");
            }
            assert!(seen.iter().all(|id| QUEST_FIELD_SPELLS.contains(&id.as_str())));
        }

        #[test]
        fn r1882001_a_full_backrow_takes_none_past_it() {
            let mut p1 = side(false, json!([]));
            p1["backrow"] = json!([
                { "def": BEAR, "lane": 1, "faceUp": false },
                { "def": BEAR, "lane": 2, "faceUp": false },
                { "def": BEAR, "lane": 3, "faceUp": false },
                { "def": BEAR, "lane": 4, "faceUp": false },
            ]);
            let s = chaos("quests", p1, json!({ "hand": [VANILLA] }));
            let lane5 = s.backrow(P1, 5).map(|card| card.def_id);
            assert!(lane5.is_some_and(|id| QUEST_FIELD_SPELLS.contains(&id.as_str())));
            assert_eq!(events_of(&s, "summoned").len(), 1);
        }

        #[test]
        fn r1882002_entry_acclaimed_adds_an_acclaimed_unit_and_replenishes_its_cost() {
            let mut s = scenario(json!({
                "seed": SEED,
                "p1": side(false, json!([])),
                "p2": { "hand": [VANILLA], "library": filler(6) },
            }));
            s.state_mut().players.p1.mana.max = 10;
            s.state_mut().players.p1.mana.current = 10;
            s.state_mut().rng_cursor = cursor_in(SEED, "acclaimed");
            s.play(ID, json!({}));
            let added = added_to(&s, P1);
            assert_eq!(added.len(), 1);
            let def = crate::card_def(&added[0].def_id);
            assert!(def.tags.contains(&Tag::Acclaimed));
            assert_eq!(def.set, SetName::Stinkyscape);
            assert_eq!(def.type_, CardType::Unit);
            assert!(!def.token);
            let mana = &s.state().players.p1.mana;
            assert_eq!(mana.current, 10 - 4 + jackioh_engine::catalog::query_cost(&def));
            assert!(mana.current <= mana.max);
        }

        #[test]
        fn r1882002_a_full_hand_burns_the_unit_and_replenishes_nothing() {
            let extra: Vec<Value> = (0..(HAND_CAP - 1)).map(|_| json!(FILLER)).collect();
            let mut s = scenario(json!({
                "seed": SEED,
                "p1": side(false, json!(extra)),
                "p2": { "hand": [VANILLA], "library": filler(6) },
            }));
            s.state_mut().players.p1.mana.max = 10;
            s.state_mut().players.p1.mana.current = 10;
            s.state_mut().rng_cursor = cursor_in(SEED, "acclaimed");
            s.play(ID, json!({}));
            assert_eq!(events_of(&s, "burned").len(), 1);
            assert_eq!(s.state().players.p1.mana.current, 10 - 4);
        }

        #[test]
        fn r4845000_r673_the_acclaimed_unit_may_be_glitch_and_refreshes_its_printed_zero() {
            let mut s = scenario(json!({
                "seed": SEED,
                "p1": side(false, json!([])),
                "p2": { "hand": [VANILLA], "library": filler(6) },
            }));
            s.state_mut().players.p1.mana.max = 10;
            s.state_mut().players.p1.mana.current = 10;
            // R673: certain odds, as a match whose System plays reach the denominator.
            s.state_mut().system_plays = Some(GLITCH_ODDS_DENOMINATOR / GLITCH_ODDS_PER_SYSTEM_PLAY);
            s.state_mut().rng_cursor = cursor_in(SEED, "acclaimed");
            s.play(ID, json!({}));
            // R4845000: the Acclaimed Unit is a card generated into a hand, so it is Glitch instead.
            let added = added_to(&s, P1);
            assert_eq!(added.len(), 1);
            assert_eq!(added[0].def_id, GLITCH_DEF_ID);
            // Its Refresh reads the card that reached the hand: Glitch's printed (0).
            let printed = jackioh_engine::catalog::query_cost(&crate::card_def(GLITCH_DEF_ID));
            assert_eq!(printed, 0);
            assert_eq!(s.state().players.p1.mana.current, 10 - 4 + printed);
        }

        #[test]
        fn r1882003_entry_freeze_switches_every_enemy_unit_to_attack_and_freezes_it() {
            let s = chaos(
                "freeze",
                {
                    let mut p1 = side(false, json!([]));
                    p1["field"] = json!([{ "def": VANILLA, "lane": 1, "position": "DEF" }]);
                    p1
                },
                json!({
                    "hand": [VANILLA],
                    "field": [
                        { "def": VANILLA, "lane": 1, "position": "DEF" },
                        { "def": MENACE, "lane": 2 },
                    ],
                }),
            );
            for lane in [1, 2] {
                let unit = s.unit(P2, lane).expect("an enemy Unit");
                assert_eq!(unit.position.unwrap_or(Position::Atk), Position::Atk);
                assert!(unit.frozen.is_some(), "lane {lane}");
            }
            let mine = s.unit(P1, 1).expect("p1's Unit");
            assert_eq!(mine.position, Some(Position::Def));
            assert!(mine.frozen.is_none());
            assert_eq!(events_of(&s, "positionSwitched").len(), 1);
            let switched = s.unit(P2, 1).expect("an enemy Unit");
            assert!(!switched.exertion.switched);
        }

        #[test]
        fn r4599000_entry_freeze_passes_an_enemy_unit_immune_to_spells_by() {
            let s = chaos(
                "freeze",
                side(false, json!([])),
                json!({
                    "hand": [VANILLA],
                    "field": [
                        { "def": VANILLA, "lane": 1, "position": "DEF" },
                        { "def": "stand-in (1) 4/4 Immune to Spells", "lane": 2, "position": "DEF" },
                    ],
                }),
            );
            let plain = s.unit(P2, 1).expect("an enemy Unit");
            assert_eq!(plain.position.unwrap_or(Position::Atk), Position::Atk);
            assert!(plain.frozen.is_some());
            let immune = s.unit(P2, 2).expect("the immune Unit");
            assert_eq!(immune.position, Some(Position::Def));
            assert!(immune.frozen.is_none());
            assert_eq!(events_of(&s, "positionSwitched").len(), 1);
        }

        #[test]
        fn r5700057_entry_humans_summons_five_human_stinkyscape_units() {
            assert_eq!(CHAOS_STINKY_HUMANS, 5);
            // A Human may move or end a unit as it arrives (#848): the seed is one whose five stay.
            let humans = |seed: &str| chaos_in(seed, cursor_in(seed, "humans"), side(false, json!([])), json!({ "hand": [VANILLA] }));
            let seed = seed_where("chaos-stinky-humans", |seed| five_humans(&humans(seed)));
            assert_eq!(last_of(&humans(&seed), "summoned").len() as i32, CHAOS_STINKY_HUMANS);
            // With one zone taken, the fifth finds none (R129).
            let mut p1 = side(false, json!([]));
            p1["field"] = json!([{ "def": VANILLA, "lane": 2 }]);
            let s = chaos_in(&seed, cursor_in(&seed, "humans"), p1, json!({ "hand": [VANILLA] }));
            assert!(last_of(&s, "summoned").len() < 5);
        }

        #[test]
        fn entry_allure_steals_every_enemy_unit_at_its_caster_s_next_turn() {
            let mut s = chaos(
                "allure",
                side(false, json!([])),
                json!({ "hand": [VANILLA], "field": [{ "def": VANILLA, "lane": 3 }] }),
            );
            let prey = s.unit(P2, 3).expect("p2's unit").id.clone();
            s.state_mut().players.p1.auto_end_turn = Some(false);
            s.state_mut().players.p2.auto_end_turn = Some(false);
            s.end_turn();
            assert_eq!(s.card(&prey).controller, P2);
            s.end_turn();
            assert_eq!(s.card(&prey).controller, P1);
        }

        fn death_rule() -> Scenario {
            let mut p1 = side(false, json!([]));
            p1["field"] = json!([{ "def": MENACE, "lane": 1 }, { "def": SIVA, "lane": 2 }]);
            let mut s = chaos(
                "deathWatch",
                p1,
                json!({
                    "hand": [VANILLA],
                    "field": [{ "def": SIVA, "lane": 1 }, { "def": VANILLA, "lane": 2 }],
                }),
            );
            s.state_mut().players.p1.auto_end_turn = Some(false);
            s.state_mut().players.p2.auto_end_turn = Some(false);
            s
        }

        #[test]
        fn r5700057_entry_death_watch_summons_two_base_siva_1s_and_an_enemy_acclaimed_death_casts_nothing() {
            let mut s = death_rule();
            assert_eq!(subsystems::death_watches_held(s.state(), P1), 1);
            for lane in 3..=4 {
                let siva = s.unit(P1, lane).expect("a summoned Siva 1");
                assert!(siva.def_id == SIVA && !siva.radiant);
            }
            // R169: its badge, in the card's own words.
            let view = serde_json::to_string(&s.view(P1)).unwrap_or_default();
            assert!(view.contains(subsystems::CHAOS_DEATH_WATCH_LABEL));
            let mine = s.unit(P1, 1).expect("p1's Menace").id.clone();
            let prey = s.unit(P2, 1).expect("p2's Siva").id.clone();
            s.attack(mine, prey.clone());
            s.expect_in_zone(prey.as_str(), "graveyard");
            assert!(casts(&s).is_empty(), "{:?}", casts(&s));
        }

        fn own_siva_dies(s: &mut Scenario) {
            let siva = s.unit(P1, 2).expect("p1's Siva").id.clone();
            let vanilla = s.unit(P2, 2).expect("p2's Vanilla").id.clone();
            s.attack(siva.clone(), vanilla);
            s.expect_in_zone(siva.as_str(), "graveyard");
        }

        #[test]
        fn r1882004_r5700057_entry_death_watch_its_caster_s_own_acclaimed_death_casts_for_them() {
            let mut s = death_rule();
            own_siva_dies(&mut s);
            let cast = casts(&s);
            assert_eq!(cast.len(), 1, "{cast:?}");
            assert_eq!(cast[0].0, "p1");
            assert!(SHIPPED_EDITIONS.contains(&cast[0].1.as_str()));
            assert_eq!(last_of(&s, "cardPlayed")[0]["costPaid"], json!(0));
        }

        #[test]
        fn r1882004_a_death_of_a_card_that_is_not_acclaimed_casts_nothing() {
            let mut p1 = side(false, json!([]));
            p1["field"] = json!([{ "def": MENACE, "lane": 1 }]);
            let mut s = chaos(
                "deathWatch",
                p1,
                json!({ "hand": [VANILLA], "field": [{ "def": VANILLA, "lane": 1 }] }),
            );
            let mine = s.unit(P1, 1).expect("p1's Menace").id.clone();
            let prey = s.unit(P2, 1).expect("p2's Vanilla").id.clone();
            s.attack(mine, prey);
            assert_eq!(last_of(&s, "destroyed").len(), 1);
            assert!(casts(&s).is_empty());
        }

        #[test]
        fn r1882004_a_fourth_death_watch_roll_does_nothing() {
            let cursor = cursor_in(SEED, "deathWatch");
            let mut s = scenario(json!({
                "seed": SEED,
                "p1": { "hand": [ID, ID, ID, ID, VANILLA], "library": filler(6), "mana": 16 },
                "p2": { "hand": [VANILLA], "library": filler(6) }
            }));
            for held in 1..=CHAOS_STINKY_DEATH_WATCH_CAP + 1 {
                s.state_mut().rng_cursor = cursor;
                s.play(ID, json!({}));
                assert_eq!(
                    last_of(&s, "chaosRolled")[0]["effects"],
                    json!([label_of("deathWatch")])
                );
                assert_eq!(
                    subsystems::death_watches_held(s.state(), P1),
                    held.min(CHAOS_STINKY_DEATH_WATCH_CAP)
                );
            }
        }

        /// R2176001: sets `player`'s count of the death watch's casts to `count` on `turn`.
        fn watch_casts(s: &mut Scenario, player: PlayerId, turn: i32, count: i32) {
            s.state_mut().players[player].death_watch_casts = Some(jackioh_engine::state::DrawCount { turn, count });
        }

        #[test]
        fn r2176001_a_player_the_watch_has_cast_for_its_bound_this_turn_casts_nothing_more() {
            let mut s = death_rule();
            let turn = s.state().turn;
            watch_casts(&mut s, P1, turn, CHAOS_STINKY_DEATH_WATCH_CASTS_PER_TURN);
            own_siva_dies(&mut s);
            assert!(casts(&s).is_empty(), "{:?}", casts(&s));
        }

        #[test]
        fn r2176001_one_cast_short_of_the_bound_still_casts_and_reaches_it() {
            let mut s = death_rule();
            let turn = s.state().turn;
            watch_casts(&mut s, P1, turn, CHAOS_STINKY_DEATH_WATCH_CASTS_PER_TURN - 1);
            own_siva_dies(&mut s);
            assert_eq!(casts(&s).len(), 1);
            assert_eq!(
                subsystems::death_watch_casts_this_turn(s.state(), P1),
                CHAOS_STINKY_DEATH_WATCH_CASTS_PER_TURN
            );
        }

        #[test]
        fn r2176001_a_count_kept_on_an_earlier_turn_reads_as_none() {
            let mut s = death_rule();
            let turn = s.state().turn;
            watch_casts(&mut s, P1, turn - 1, CHAOS_STINKY_DEATH_WATCH_CASTS_PER_TURN);
            assert_eq!(subsystems::death_watch_casts_this_turn(s.state(), P1), 0);
            own_siva_dies(&mut s);
            assert_eq!(casts(&s).len(), 1);
            assert_eq!(subsystems::death_watch_casts_this_turn(s.state(), P1), 1);
        }

        #[test]
        fn entry_golem_summons_a_stinkyscape_golem() {
            let mut s = chaos("golem", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let golem = s.unit(P1, 1).expect("a Golem");
            assert_eq!(golem.def_id, GOLEM);
            assert!(!golem.radiant);
            s.expect_stats(golem.id.as_str(), json!({ "attack": 8, "health": 8 }));
        }

        #[test]
        fn entry_recast_casts_a_shipped_edition() {
            let s = chaos("recast", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let cast: Vec<Value> = events_of(&s, "cardPlayed").into_iter().skip(1).collect();
            assert!(!cast.is_empty());
            assert_eq!(cast[0]["costPaid"], json!(0));
            // R1420: the pool is the shipped sets' editions, this set's own two among them.
            assert!(SHIPPED_EDITIONS.contains(&cast[0]["defId"].as_str().unwrap_or("")));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r423_three_different_entries_in_list_order() {
            let cursor = cursor_where(SEED, |at| rolled_names(SEED, at, true) == ["ethics", "dandy", "golem"]);
            let s = chaos_in(SEED, cursor, side(true, json!([])), json!({ "hand": [VANILLA] }));
            assert_eq!(
                events_of(&s, "chaosRolled")[0]["effects"],
                json!([label_of("ethics"), label_of("dandy"), label_of("golem")])
            );
            let ids: Vec<String> = added_to(&s, P1).iter().map(|card| card.def_id.clone()).collect();
            assert_eq!(ids, vec![ETHICS, VANGUARD, ARCTIC_CITADEL]);
            assert_lad_and_citadel(&s);
            assert_eq!(s.unit(P1, 2).map(|unit| unit.def_id), Some(GOLEM.to_string()));
            let order: Vec<&str> = subsystems::CHAOS_STINKY_EFFECTS.iter().map(|entry| entry.name).collect();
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
        fn r5700057_the_radiant_face_s_death_watch_summons_base_siva_1s_and_its_humans_are_five() {
            let cursor = cursor_where(SEED, |at| rolled_names(SEED, at, true) == ["freeze", "deathWatch", "golem"]);
            let s = chaos_in(SEED, cursor, side(true, json!([])), json!({ "hand": [VANILLA] }));
            for lane in 1..=2 {
                assert!(s.unit(P1, lane).is_some_and(|siva| siva.def_id == SIVA && !siva.radiant));
            }
            assert_eq!(subsystems::death_watches_held(s.state(), P1), 1);
            let humans = |seed: &str| {
                let at = cursor_where(seed, |at| rolled_names(seed, at, true) == ["ethics", "humans", "allure"]);
                chaos_in(seed, at, side(true, json!([])), json!({ "hand": [VANILLA] }))
            };
            let seed = seed_where("chaos-stinky-radiant-humans", |seed| five_humans(&humans(seed)));
            assert!(five_humans(&humans(&seed)));
        }
    }
}
