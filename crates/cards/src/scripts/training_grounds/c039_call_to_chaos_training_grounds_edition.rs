//! SPEC §8.11 TG #39 Call to Chaos (Training-Grounds Edition) (R28, R87, R423, R436, R767000, R1420, R2194000,
//! R2200000–R2200004, R3135000, R4154304, R5347013, R5700055).
//! Core #95's subsystem (`subsystems::call_to_chaos`) with this edition's table (`CHAOS_TG_EFFECTS`,
//! `subsystems/call_to_chaos_training_grounds.rs`): the roll, the announcement (R436), the chain cap (R28) and
//! the Radiant's order (R423) are shared by every edition. The face is passed explicitly, as C+ #73's file
//! does. The numbers are the engine's (`config.rs`), so no old script for before v0.5.11r (R3135000, R767000).
//! `script_v0_6_6h`, `script_kept_5347` and `script_before_5700` roll the engine's older tables for those replays.
//! The table's entries, in the engine's subsystem: the two Rush Tokens summoned (R64) and Taunt and Divine Shield
//! granted to every Unit card of its caster's, hidden ones silently (R440, R2200001); the Refresh that never gains cards
//! (R364, R2200001); the picks of the set's non-token cards, never this one, no repeat until the pool runs out (R3563000,
//! R387, R2194001, R380); entry 5's Cry-less summons into an open zone (R1, R129); the rest-of-game Rush and Pierce
//! modifiers (R1859007, R2200003); the alternate start-of-turn Call, Glitch on R673's odds (R4845000), and its cap
//! (R2200002). The script declares no numbers: the outcomes are the engine's table (R1748003).

use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-039";

/// The card rolling `table`: one random effect of the ten on the base face; on the Radiant face (R423) three
/// different ones, resolved in the order the list writes them.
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
    rolling(subsystems::CHAOS_TG_EFFECTS)
}

pub fn script_before_5700() -> CardScripts {
    rolling(subsystems::CHAOS_TG_EFFECTS_BEFORE_5700)
}

/// R767000, R5347013: what it rolled before entries 4 and 5 were cut; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_kept_5347() -> CardScripts {
    rolling(subsystems::CHAOS_TG_EFFECTS_BEFORE_5347)
}

/// R767000, R4154304: what it rolled through v0.6.6h, before six entries were cut.
pub fn script_v0_6_6h() -> CardScripts {
    rolling(subsystems::CHAOS_TG_EFFECTS_V0_6_6H)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    /// The Call to Chaos pool of the sets that ship (R380, R1420, R2200004), this edition among them.
    // Vainglorious #192 and #193 since its release (R8144000).
    const SHIPPED_EDITIONS: [&str; 10] = [
        "core-095",
        "classicplus-073",
        "meditative-095",
        "stinkyscape-150",
        "stinkyscape-151",
        ID,
        "stinkyscapeplus-142",
        "felinorsvshumans-100",
        "vainglorious-192",
        "vainglorious-193",
    ];
    const DESIGN: &str = "traininggrounds-040";
    const GOLEM: &str = "traininggrounds-039-1";
    const VANILLA: &str = "core-008";
    const BEAR: &str = "core-060"; // Bear Honeypot: a Trap

    /// What every Call to Chaos prints (R3135000): entry 9's adds cost it, no override.
    const CALL_PRICE: i32 = 5;
    /// The price of the cards entries 3 and 6 add, and the mana they gain (R3135000).
    const CARD_PRICE: i32 = 1;

    const SEED: &str = "chaos-training-grounds";
    const SWEEP: u32 = 800;
    const GAMES: u32 = 6;

    fn rolled_names(seed: &str, cursor: u32, radiant: bool) -> Vec<&'static str> {
        let mut rng = Rng::new(seed, cursor);
        subsystems::roll_chaos_effects(&mut rng, radiant, Some(subsystems::CHAOS_TG_EFFECTS))
            .iter()
            .map(|effect| effect.name)
            .collect()
    }

    fn cursor_in(seed: &str, name: &str) -> u32 {
        cursor_where(seed, |cursor| rolled_names(seed, cursor, false).first() == Some(&name))
    }

    fn label_of(name: &str) -> &'static str {
        subsystems::CHAOS_TG_EFFECTS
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
        chaos_in(seed, cursor_in(seed, entry), side(false, json!([])), json!({ "hand": [VANILLA] }))
    }

    // Differs from Scenario::events_of: the events as JSON (`Vec<Value>`), not typed `GameEvent`s.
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

    fn has(s: &Scenario, card: &CardInstance, kind: KeywordKind) -> bool {
        jackioh_engine::layers::unit_has(s.state(), card, kind)
    }

    /// R2200000: a non-token card of the Training Grounds set, never this one (R387).
    fn is_tg_card(def_id: &str) -> bool {
        let def = crate::card_def(def_id);
        def.set == SetName::TrainingGrounds && !def.token && def_id != ID
    }

    /// The Calls to Chaos entry 9 added to p1's hand and still there, by def id; this edition is a Call to
    /// Chaos too (R2200004), so the copies a test holds back are not among them.
    fn added_calls(s: &Scenario) -> Vec<CardInstance> {
        added_to(s, P1)
            .into_iter()
            .filter(|card| crate::card_def(&card.def_id).tags.contains(&Tag::CallToChaos))
            .collect()
    }

    #[test]
    fn r436_each_entry_s_label_is_a_clause_of_the_card_s_printed_list_in_the_printed_order() {
        crate::register_all();
        let def = crate::card_def(ID);
        for text in [def.base.text.to_lowercase(), def.radiant.text.to_lowercase()] {
            let mut from = 0;
            for entry in subsystems::CHAOS_TG_EFFECTS {
                let label = entry.label.to_lowercase();
                let at = text[from..].find(&label).map(|at| at + from);
                assert!(at.is_some(), "{}", entry.label);
                from = at.unwrap_or(from) + label.len();
            }
        }
        assert_eq!(subsystems::CHAOS_TG_EFFECTS.len(), 10);
    }

    #[test]
    fn r3135000_r4154304_each_changed_entry_names_its_new_number_and_the_unchanged_ones_keep_theirs() {
        let labels: Vec<&str> = subsystems::CHAOS_TG_EFFECTS.iter().map(|entry| entry.label).collect();
        assert_eq!(
            labels,
            vec![
                "Summon 2 Rush Tokens, then give your Units on the field, in your hand and in your deck Taunt and Divine Shield",
                "Fill your hand with Goetzmann Game Designs and replenish 2 mana",
                "Add 3 random Training Grounds cards to your hand, which cost (1), and gain 2 mana",
                "Gain 4 mana and draw 2 cards",
                "Summon 3 random Training Grounds permanents",
                "Add 2 random Radiant Training Grounds cards to your hand, which cost (1), and gain 1 mana",
                "Summon 3 Rush Tokens, and for the rest of the game your Units have Rush and Pierce",
                "Summon a Training-Grounds Golem",
                "At the start of every turn of yours for the rest of the game, add a random Radiant Call to Chaos to your hand",
                "Cast a random Call to Chaos",
            ]
        );
        assert_eq!(
            (CHAOS_TG_RUSH_TOKENS, CHAOS_TG_REFRESH, CHAOS_TG_CARDS, CHAOS_TG_MANA, CHAOS_TG_PERMANENTS, CHAOS_TG_ARMY_TOKENS),
            (2, 2, 3, 4, 3, 3)
        );
        crate::register_all();
        let def = crate::card_def(ID);
        for text in [&def.base.text, &def.radiant.text] {
            assert!(!text.contains("(0)") && !text.contains("second turn") && !text.contains("now and"), "{text}");
        }
    }

    /// R767000, R5347013: the script kept for replays before #5347 rolls the old table: entry 4's 5 mana, entry 5's 4 permanents.
    #[test]
    fn r767000_r5347013_the_kept_script_rolls_the_table_before_issue_5347() {
        let labels = |table: &[subsystems::ChaosEffectDef]| -> Vec<&str> { table.iter().map(|entry| entry.label).collect() };
        let kept = labels(subsystems::CHAOS_TG_EFFECTS_BEFORE_5347);
        let now = labels(subsystems::CHAOS_TG_EFFECTS_BEFORE_5700);
        assert_eq!(kept[3], "Gain 5 mana and draw 2 cards");
        assert_eq!(kept[4], "Summon 4 random Training Grounds permanents");
        assert_eq!((now[3], now[4]), ("Gain 4 mana and draw 2 cards", "Summon 3 random Training Grounds permanents"));
        for at in [0, 1, 2, 5, 6, 7, 8, 9] {
            assert_eq!(kept[at], now[at], "entry {}", at + 1);
        }
        crate::under_kept(ID, script_kept_5347(), || {
            let s = chaos("mana", side(false, json!([])), json!({ "hand": [VANILLA] }));
            assert_eq!(s.state().players.p1.mana.current, 10 - CALL_PRICE + 5);
        });
    }

    #[test]
    fn r767000_r5700055_the_kept_script_summons_two_tokens_with_trample_and_adds_base_calls() {
        let labels = |table: &[subsystems::ChaosEffectDef]| -> Vec<&str> { table.iter().map(|entry| entry.label).collect() };
        let (kept, now) = (labels(subsystems::CHAOS_TG_EFFECTS_BEFORE_5700), labels(subsystems::CHAOS_TG_EFFECTS));
        assert_eq!(kept[6], "Summon 2 Rush Tokens, and for the rest of the game your Units have Rush, Trample and Pierce");
        assert_eq!(kept[8], subsystems::CHAOS_TG_ALTERNATE_LABEL_BEFORE_5700);
        for at in [0, 1, 2, 3, 4, 5, 7, 9] {
            assert_eq!(kept[at], now[at], "entry {}", at + 1);
        }
        crate::under_kept(ID, script_before_5700(), || {
            let s = chaos("army", side(false, json!([])), json!({ "hand": [VANILLA] }));
            assert!(s.unit(P1, CHAOS_TG_ARMY_TOKENS_BEFORE_5700 + 1).is_none());
            assert!(has(&s, &s.unit(P1, 1).expect("a token"), KeywordKind::Trample));
            let mut s = chaos("alternate", side(false, json!([])), json!({ "hand": [VANILLA] }));
            s.state_mut().players.p1.auto_end_turn = Some(false);
            s.state_mut().players.p2.auto_end_turn = Some(false);
            s.end_turn();
            s.end_turn();
            assert!(added_calls(&s).iter().all(|card| !card.radiant));
            assert_eq!(added_calls(&s).len(), 1);
        });
    }

    /// R767000, R4154304: the script kept for v0.6.6h rolls its old table: six entries at their old numbers.
    #[test]
    fn r767000_r4154304_the_script_kept_for_v0_6_6h_rolls_the_v0_6_6h_table() {
        let labels: Vec<&str> = subsystems::CHAOS_TG_EFFECTS_V0_6_6H.iter().map(|entry| entry.label).collect();
        assert_eq!(
            labels,
            vec![
                "Summon 3 Rush Tokens, then give your Units on the field, in your hand and in your deck Taunt and Divine Shield",
                "Fill your hand with Goetzmann Game Designs and replenish 3 mana",
                "Add 4 random Training Grounds cards to your hand, which cost (1), and gain 2 mana",
                "Gain 6 mana and draw 2 cards",
                "Summon 5 random Training Grounds permanents",
                "Add 2 random Radiant Training Grounds cards to your hand, which cost (1), and gain 1 mana",
                "Summon 3 Rush Tokens, and for the rest of the game your Units have Rush, Trample and Pierce",
                "Summon a Training-Grounds Golem",
                "At the start of every turn of yours for the rest of the game, add a random Call to Chaos to your hand",
                "Cast a random Call to Chaos",
            ]
        );
        let names = |table: &[subsystems::ChaosEffectDef]| -> Vec<&'static str> {
            table.iter().map(|entry| entry.name).collect()
        };
        assert_eq!(names(subsystems::CHAOS_TG_EFFECTS_V0_6_6H), names(subsystems::CHAOS_TG_EFFECTS));
        assert_eq!(
            (
                CHAOS_TG_RUSH_TOKENS_V0_6_6H,
                CHAOS_TG_REFRESH_V0_6_6H,
                CHAOS_TG_CARDS_V0_6_6H,
                CHAOS_TG_MANA_V0_6_6H,
                CHAOS_TG_PERMANENTS_V0_6_6H,
                CHAOS_TG_ARMY_TOKENS_V0_6_6H
            ),
            (3, 3, 4, 6, 5, 3)
        );
        crate::under_kept(ID, script_v0_6_6h(), || {
            let s = chaos("mana", side(false, json!([])), json!({ "hand": [VANILLA] }));
            assert_eq!(s.state().players.p1.mana.current, 10 - CALL_PRICE + CHAOS_TG_MANA_V0_6_6H);
            let s = chaos("army", side(false, json!([])), json!({ "hand": [VANILLA] }));
            for lane in 1..=CHAOS_TG_ARMY_TOKENS_V0_6_6H {
                assert_eq!(s.unit(P1, lane).map(|unit| unit.def_id), Some(RUSH_TOKEN.to_string()));
            }
        });
    }

    #[test]
    fn each_of_the_ten_entries_is_rolled_over_the_seeds() {
        let mut seen: Vec<&str> = Vec::new();
        for cursor in 0..SWEEP {
            seen.extend(rolled_names(SEED, cursor, false));
        }
        for entry in subsystems::CHAOS_TG_EFFECTS {
            assert!(seen.contains(&entry.name), "{} never rolled", entry.name);
        }
    }

    #[test]
    fn r2194000_the_card_is_of_the_training_grounds_set_which_ships_since_its_release() {
        crate::register_all();
        let def = crate::card_def(ID);
        assert_eq!(def.set, SetName::TrainingGrounds);
        assert!(set_ships(def.set));
    }

    mod base {
        use super::*;

        #[test]
        fn r436_both_players_read_the_rolled_clause() {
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
                assert_eq!(rolled[0]["effects"], json!([label_of("golem")]));
            }
            s.expect_in_zone(ID, "graveyard");
        }

        #[test]
        fn r2200001_entry_fortify_summons_two_tokens_then_gives_every_unit_card_taunt_and_divine_shield() {
            let mut p1 = side(false, json!([BEAR]));
            p1["field"] = json!([{ "def": VANILLA, "lane": 4 }]);
            p1["library"] = json!([VANILLA, BEAR, VANILLA]);
            let s = chaos(
                "fortify",
                p1,
                json!({ "hand": [VANILLA], "field": [{ "def": VANILLA, "lane": 1 }] }),
            );
            for lane in 1..=CHAOS_TG_RUSH_TOKENS {
                let token = s.unit(P1, lane).expect("a Rush Token");
                assert_eq!(token.def_id, RUSH_TOKEN);
                assert!(!token.radiant, "a base face");
            }
            let mut units: Vec<CardInstance> = s.state().players.p1.units.iter().flatten().flatten().cloned().collect();
            units.extend(s.hand(P1));
            units.extend(s.state().players.p1.library.iter().cloned());
            let units: Vec<CardInstance> =
                units.into_iter().filter(|card| crate::card_def(&card.def_id).type_ == CardType::Unit).collect();
            assert_eq!(units.len(), 6);
            for card in &units {
                assert!(has(&s, card, KeywordKind::Taunt), "{} Taunt", card.def_id);
                assert!(has(&s, card, KeywordKind::DivineShield), "{} Divine Shield", card.def_id);
            }
            let theirs = s.unit(P2, 1).expect("their Unit");
            assert!(!has(&s, &theirs, KeywordKind::DivineShield));
        }

        #[test]
        fn r2200001_r4154304_entry_designs_fills_the_hand_then_replenishes_up_to_two() {
            let mut p1 = side(false, json!([]));
            p1["mana"] = json!(CALL_PRICE);
            let s = chaos("designs", p1, json!({ "hand": [VANILLA] }));
            let cap = hand_cap_of(s.state(), P1);
            let hand = s.hand(P1);
            assert_eq!(hand.len() as i32, cap);
            assert_eq!(hand.iter().filter(|card| card.def_id == DESIGN).count() as i32, cap - 1);
            // All of it spent on this card, then Replenish 2 gives back up to 2, never past max.
            let mana = &s.state().players.p1.mana;
            assert_eq!(CHAOS_TG_REFRESH, 2);
            assert_eq!(mana.current, 2.min(mana.max));
        }

        #[test]
        fn r2200001_entry_designs_replenish_gives_nothing_at_or_above_max() {
            let s = chaos("designs", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let mana = &s.state().players.p1.mana;
            // 10 less this card's 5 is still at max: Replenish is no gain (R364).
            assert!(mana.current >= mana.max);
            assert_eq!(mana.current, 10 - CALL_PRICE);
        }

        #[test]
        fn r2200000_r4154304_entry_cards_adds_three_training_grounds_cards_at_one_never_this_and_gains_two_mana() {
            assert_eq!((CHAOS_TG_CARDS, CHAOS_TG_CARD_COST, CHAOS_TG_CARDS_MANA), (3, CARD_PRICE, 2));
            for n in 0..GAMES {
                let s = chaos_seeded(&format!("{SEED}-cards-{n}"), "cards");
                let added = added_to(&s, P1);
                assert_eq!(added.len(), 3);
                for card in &added {
                    assert!(is_tg_card(&card.def_id), "{}", card.def_id);
                    assert!(!card.radiant);
                    assert_eq!(card.cost_override, Some(CARD_PRICE));
                    assert_eq!(cost_of(&s, card), CARD_PRICE);
                }
                // 10 mana less this card's 5, then the 2 gained once the cards are in the hand.
                assert_eq!(s.state().players.p1.mana.current, 10 - CALL_PRICE + 2);
            }
        }

        #[test]
        fn r3135000_the_mana_of_entries_three_and_six_is_gained_though_a_full_hand_burns_the_cards() {
            for (entry, gained) in [("cards", 2), ("radiant", 1)] {
                let mut p1 = side(false, json!([]));
                let Value::Array(hand) = &mut p1["hand"] else {
                    panic!("a hand");
                };
                while (hand.len() as i32) < HAND_CAP {
                    hand.push(json!(VANILLA));
                }
                let s = chaos(entry, p1, json!({ "hand": [VANILLA] }));
                // The Call left the hand and nine cards remain: one room, so only one card was added.
                assert!(added_to(&s, P1).len() < 2, "{entry}: the full hand burned some");
                assert_eq!(s.state().players.p1.mana.current, 10 - CALL_PRICE + gained, "{entry}");
            }
        }

        /// R5347013: entry 4 gains 4 mana and draws 2.
        #[test]
        fn r5347013_r4154304_entry_mana_gains_four_and_draws_two() {
            let s = chaos("mana", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let mana = &s.state().players.p1.mana;
            assert_eq!((CHAOS_TG_MANA, CHAOS_TG_DRAW), (4, 2));
            assert_eq!(mana.current, 10 - CALL_PRICE + 4);
            assert_eq!(s.state().players.p1.library.len(), 6 - 2);
        }

        /// R5347013: entry 5 summons 3 random Training Grounds permanents.
        #[test]
        fn r2200000_r5347013_entry_permanents_summons_three_training_grounds_permanents_by_type() {
            assert_eq!(CHAOS_TG_PERMANENTS, 3);
            let mut most = 0;
            for n in 0..GAMES {
                let s = chaos_seeded(&format!("{SEED}-permanents-{n}"), "permanents");
                let summoned = events_of(&s, "summoned");
                assert!(!summoned.is_empty());
                assert!(summoned.len() <= 3, "{}", summoned.len());
                most = most.max(summoned.len());
                for event in &summoned {
                    let def_id = event["defId"].as_str().unwrap_or("");
                    assert!(is_tg_card(def_id), "{def_id}");
                    assert_ne!(crate::card_def(def_id).type_, CardType::Spell);
                }
                // Each card stands in the row its type names, a Trap face-down.
                for card in s.state().players.p1.units.iter().flatten().flatten() {
                    assert_eq!(crate::card_def(&card.def_id).type_, CardType::Unit);
                }
                for card in s.state().players.p1.backrow.iter().flatten() {
                    let type_ = crate::card_def(&card.def_id).type_;
                    assert_ne!(type_, CardType::Unit);
                    if matches!(type_, CardType::Trap | CardType::FieldTrap) {
                        assert_ne!(card.face_up, Some(true), "{} face-down", card.def_id);
                    }
                }
            }
            assert_eq!(most, 3, "three picks, each in an open zone, are all summoned");
        }

        #[test]
        fn r2200000_r3135000_entry_radiant_adds_two_radiant_training_grounds_cards_at_one_and_gains_one_mana() {
            assert_eq!((CHAOS_TG_RADIANT_CARDS, CHAOS_TG_RADIANT_MANA), (2, 1));
            for n in 0..GAMES {
                let s = chaos_seeded(&format!("{SEED}-radiant-{n}"), "radiant");
                let added = added_to(&s, P1);
                assert_eq!(added.len(), 2);
                for card in &added {
                    assert!(is_tg_card(&card.def_id), "{}", card.def_id);
                    assert!(card.radiant);
                    assert_eq!(card.cost_override, Some(CARD_PRICE));
                    assert_eq!(cost_of(&s, card), CARD_PRICE);
                }
                assert_eq!(s.state().players.p1.mana.current, 10 - CALL_PRICE + 1);
            }
        }

        #[test]
        fn r2200003_r5700055_entry_army_summons_three_tokens_and_every_unit_has_rush_and_pierce_for_good() {
            let mut s = chaos("army", side(false, json!([])), json!({ "hand": [VANILLA] }));
            assert_eq!(CHAOS_TG_ARMY_TOKENS, 3);
            for lane in 1..=3 {
                assert_eq!(s.unit(P1, lane).map(|unit| unit.def_id), Some(RUSH_TOKEN.to_string()));
            }
            assert!(s.unit(P1, 4).is_none());
            let lent: Vec<Keyword> = s
                .state()
                .players
                .p1
                .mods
                .iter()
                .filter_map(|held| match &held.kind {
                    ModifierKind::UnitsHaveKeyword { keyword, .. } => Some(keyword.clone()),
                    _ => None,
                })
                .collect();
            let kinds: Vec<KeywordKind> = lent.iter().map(Keyword::kind).collect();
            assert_eq!(kinds, vec![KeywordKind::Rush, KeywordKind::Pierce]);
            s.state_mut().players.p1.auto_end_turn = Some(false);
            s.state_mut().players.p2.auto_end_turn = Some(false);
            s.end_turn();
            s.end_turn();
            // The leftmost open zone, beside the three tokens (R64).
            s.play(VANILLA, json!({}));
            let vanilla = s.unit(P1, 4).expect("the Vanilla");
            assert_eq!(vanilla.def_id, VANILLA);
            for kind in [KeywordKind::Rush, KeywordKind::Pierce] {
                assert!(has(&s, &vanilla, kind), "{kind:?}");
            }
            assert!(!has(&s, &vanilla, KeywordKind::Trample));
            assert!(s.unit(P2, 1).is_none_or(|unit| !has(&s, &unit, KeywordKind::Rush)));
        }

        #[test]
        fn entry_golem_summons_a_base_training_grounds_golem() {
            let s = chaos("golem", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let golem = s.unit(P1, 1).expect("a Golem");
            assert_eq!(golem.def_id, GOLEM);
            assert!(!golem.radiant);
            assert!(s.unit(P1, 2).is_none());
        }

        #[test]
        fn r3135000_entry_alternate_adds_none_now_and_one_at_the_start_of_each_of_its_caster_s_turns() {
            assert_eq!(CHAOS_TG_EVERY, 1);
            let mut s = chaos("alternate", side(false, json!([])), json!({ "hand": [VANILLA] }));
            assert!(added_calls(&s).is_empty());
            assert_eq!(subsystems::alternate_effects_held(s.state(), P1), 1);
            assert_eq!(subsystems::alternate_effects_held(s.state(), P2), 0);
            // R169: its badge both players read, in the designer's words.
            assert_eq!(
                subsystems::CHAOS_TG_ALTERNATE_LABEL,
                "At the start of every turn of yours for the rest of the game, add a random Radiant Call to Chaos to your hand"
            );
            assert!(
                js(&s.view(P2))["opponent"]["modifiers"]
                    .as_array()
                    .is_some_and(|mods| mods
                        .iter()
                        .any(|entry| entry["label"] == json!(subsystems::CHAOS_TG_ALTERNATE_LABEL)))
            );
            s.state_mut().players.p1.auto_end_turn = Some(false);
            s.state_mut().players.p2.auto_end_turn = Some(false);
            let mut counts = Vec::new();
            // The caster's next three turns, each after an opponent's: one Call each, the opponent's own
            // turns adding none.
            for _ in 0..3 {
                s.end_turn();
                assert_eq!(added_calls(&s).len(), counts.last().copied().unwrap_or(0));
                s.end_turn();
                counts.push(added_calls(&s).len());
            }
            assert_eq!(counts, vec![1, 2, 3]);
            for card in added_calls(&s) {
                assert!(SHIPPED_EDITIONS.contains(&card.def_id.as_str()), "{}", card.def_id);
            }
            assert!(
                s.hand(P2)
                    .iter()
                    .all(|card| !crate::card_def(&card.def_id).tags.contains(&Tag::CallToChaos))
            );
        }

        #[test]
        fn r3135000_the_calls_it_adds_cost_what_they_print() {
            let mut s = chaos("alternate", side(false, json!([])), json!({ "hand": [VANILLA] }));
            s.state_mut().players.p1.auto_end_turn = Some(false);
            s.state_mut().players.p2.auto_end_turn = Some(false);
            s.end_turn();
            s.end_turn();
            let added = added_calls(&s);
            assert_eq!(added.len(), 1);
            // No `costOverride`: the printed (5), which every edition prints.
            assert_eq!(added[0].cost_override, None);
            assert_eq!(cost_of(&s, &added[0]), CALL_PRICE);
            assert_eq!(js(&crate::card_def(&added[0].def_id).cost), json!(CALL_PRICE));
            assert!(added[0].radiant, "R5700055");
        }

        #[test]
        fn r4845000_r673_the_call_entry_alternate_adds_may_be_glitch() {
            let mut s = chaos("alternate", side(false, json!([])), json!({ "hand": [VANILLA] }));
            // R673: certain odds, as a match whose System plays reach the denominator.
            s.state_mut().system_plays = Some(GLITCH_ODDS_DENOMINATOR / GLITCH_ODDS_PER_SYSTEM_PLAY);
            s.state_mut().players.p1.auto_end_turn = Some(false);
            s.state_mut().players.p2.auto_end_turn = Some(false);
            s.end_turn();
            s.end_turn();
            // R4845000: the Call added at the start of the caster's turn is a card generated into a hand.
            assert!(added_calls(&s).is_empty());
            let glitches = s.hand(P1).into_iter().filter(|card| card.def_id == GLITCH_DEF_ID).count();
            assert_eq!(glitches, 1);
            assert!(s.hand(P2).iter().all(|card| card.def_id != GLITCH_DEF_ID));
        }

        #[test]
        fn r3135000_r2200002_an_extra_turn_counts_as_one_of_the_caster_s_turns() {
            let mut s = chaos("alternate", side(false, json!([])), json!({ "hand": [VANILLA] }));
            assert!(added_calls(&s).is_empty());
            s.state_mut().players.p1.auto_end_turn = Some(false);
            s.state_mut().players.p2.auto_end_turn = Some(false);
            // R846: the extra turn is taken at once when this one ends, so the opponent has none between.
            s.state_mut().players.p1.extra_turns = Some(1);
            let begun = s.state().players.p1.turns_started;
            s.end_turn();
            assert_eq!(s.state().players.p1.turns_started, begun + 1);
            assert_eq!(s.state().active, P1);
            assert_eq!(added_calls(&s).len(), 1);
            s.end_turn();
            s.end_turn();
            assert_eq!(s.state().players.p1.turns_started, begun + 2);
            assert_eq!(added_calls(&s).len(), 2);
        }

        #[test]
        fn r3135000_a_roll_at_the_cap_does_nothing() {
            crate::register_all();
            let cursor = cursor_in(SEED, "alternate");
            let hand: Vec<Value> =
                (0..=CHAOS_TG_ALTERNATE_CAP).map(|_| json!(ID)).chain([json!(VANILLA)]).collect();
            let mut s = scenario(json!({
                "seed": SEED,
                "p1": { "hand": hand, "library": filler(6), "mana": 25 },
                "p2": { "hand": [VANILLA], "library": filler(6) }
            }));
            assert_eq!(CHAOS_TG_ALTERNATE_CAP, 3);
            for held in 1..=CHAOS_TG_ALTERNATE_CAP + 1 {
                s.state_mut().rng_cursor = cursor;
                s.play(ID, json!({}));
                assert_eq!(
                    s.last_events()
                        .iter()
                        .filter(|event| event.event_type().as_str() == "chaosRolled")
                        .map(js)
                        .next()
                        .map(|event| event["effects"].clone()),
                    Some(json!([label_of("alternate")]))
                );
                assert_eq!(
                    subsystems::alternate_effects_held(s.state(), P1),
                    held.min(CHAOS_TG_ALTERNATE_CAP)
                );
                assert!(added_calls(&s).is_empty(), "nothing is added as the card resolves");
            }
            // The fourth roll made no fourth effect: the next turn adds three Calls, not four.
            s.state_mut().players.p1.auto_end_turn = Some(false);
            s.state_mut().players.p2.auto_end_turn = Some(false);
            s.end_turn();
            s.end_turn();
            assert_eq!(added_calls(&s).len() as i32, CHAOS_TG_ALTERNATE_CAP);
        }

        /// BUILD M13 TG 39, R28, R215: tests cast of another edition at chain depth 1.
        #[test]
        fn r2200004_entry_recast_casts_a_shipped_edition_at_chain_depth_one() {
            crate::register_all();
            let saved = jackioh_engine::scripts::registered_scripts();
            let (runs_in, runs) = std::sync::mpsc::channel::<(String, i32)>();
            let report: Hook = hook(move |ctx| {
                let id = ctx.self_.as_ref().map(|card| card.id.clone()).unwrap_or_default();
                let _ = runs_in.send((id, subsystems::chaos_chain_of(ctx.self_.as_ref())));
                vec![]
            });
            let mut scripts = saved.clone();
            for edition in SHIPPED_EDITIONS.iter().filter(|edition| **edition != ID) {
                let face = Script {
                    cry: Some(report.clone()),
                    ..Script::default()
                };
                scripts.insert(edition.to_string(), CardScripts { base: face.clone(), radiant: face });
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

            for cursor in (0..SWEEP).filter(|at| rolled_names(SEED, *at, false).first() == Some(&"recast")) {
                let s = chaos_in(SEED, cursor, side(false, json!([])), json!({ "hand": [VANILLA] }));
                let cast: Vec<Value> = events_of(&s, "cardPlayed").into_iter().skip(1).collect();
                assert!(!cast.is_empty(), "cursor {cursor}: the recast cast a card");
                let def_id = cast[0]["defId"].as_str().unwrap_or("").to_string();
                let depths: Vec<(String, i32)> = runs.try_iter().collect();
                if def_id == ID {
                    continue;
                }
                assert!(SHIPPED_EDITIONS.contains(&def_id.as_str()), "{def_id}");
                assert_eq!(cast[0]["costPaid"], json!(0));
                assert_ne!(cast[0]["radiant"], json!(true));
                // R28: the played card is depth 0, so the card it casts is the chain's first cast.
                let cast_id = cast[0]["instanceId"].as_str().unwrap_or("").to_string();
                assert_eq!(depths, vec![(cast_id, 1)], "{def_id}");
                return;
            }
            panic!("no cursor below {SWEEP} rolls the recast into another edition");
        }

        /// The pool that names no set holds this card, in catalog order, before Stinkyscape+'s #142.
        #[test]
        fn r2200004_once_its_set_ships_the_call_to_chaos_pool_holds_this_card() {
            crate::register_all();
            // Read as it is, not as the pool probe (#3117) rotates it: this tests its content and order.
            let pool: Vec<String> = jackioh_engine::testkit::with_pool_shift(0, || {
                catalog::query(&json_as(json!({ "tags": ["Call to Chaos"] })))
            })
            .iter()
            .map(|def| def.id.clone())
            .collect();
            assert_eq!(pool, SHIPPED_EDITIONS.map(String::from).to_vec());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r423_three_different_entries_in_list_order() {
            let cursor =
                cursor_where(SEED, |at| rolled_names(SEED, at, true) == ["fortify", "mana", "golem"]);
            let s = chaos_in(SEED, cursor, side(true, json!([])), json!({ "hand": [VANILLA] }));
            assert_eq!(
                events_of(&s, "chaosRolled")[0]["effects"],
                json!([label_of("fortify"), label_of("mana"), label_of("golem")])
            );
            for lane in 1..=CHAOS_TG_RUSH_TOKENS {
                assert_eq!(s.unit(P1, lane).map(|unit| unit.def_id), Some(RUSH_TOKEN.to_string()));
            }
            assert_eq!(
                s.unit(P1, CHAOS_TG_RUSH_TOKENS + 1).map(|unit| unit.def_id),
                Some(GOLEM.to_string())
            );
            assert_eq!(s.state().players.p1.mana.current, 10 - CALL_PRICE + CHAOS_TG_MANA);
            let order: Vec<&str> = subsystems::CHAOS_TG_EFFECTS.iter().map(|entry| entry.name).collect();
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
        fn r3135000_the_radiant_face_resolves_the_changed_entries_in_list_order() {
            let cursor = cursor_where(SEED, |at| rolled_names(SEED, at, true) == ["cards", "mana", "radiant"]);
            let s = chaos_in(SEED, cursor, side(true, json!([])), json!({ "hand": [VANILLA] }));
            assert_eq!(
                events_of(&s, "chaosRolled")[0]["effects"],
                json!([label_of("cards"), label_of("mana"), label_of("radiant")])
            );
            // The two cards the Mana entry draws are not among them: the deck is Stockpiles.
            let added: Vec<CardInstance> =
                added_to(&s, P1).into_iter().filter(|card| is_tg_card(&card.def_id)).collect();
            assert_eq!(added.len(), 3 + 2);
            assert!(added.iter().all(|card| cost_of(&s, card) == CARD_PRICE));
            assert_eq!(added.iter().filter(|card| card.radiant).count(), 2);
            // 10 less this card's 5, then +2, +4 (R5347013) and +1 in list order.
            assert_eq!(s.state().players.p1.mana.current, 10 - CALL_PRICE + 2 + 4 + 1);
            assert_eq!(s.state().players.p1.library.len(), 6 - 2);
        }

        #[test]
        fn r5700055_the_radiant_face_s_army_and_alternate_give_three_tokens_rush_and_pierce_and_radiant_calls() {
            let cursor = cursor_where(SEED, |at| {
                let names = rolled_names(SEED, at, true);
                names[1..] == ["army", "alternate"] && ["cards", "mana", "radiant"].contains(&names[0])
            });
            let mut s = chaos_in(SEED, cursor, side(true, json!([])), json!({ "hand": [VANILLA] }));
            for lane in 1..=CHAOS_TG_ARMY_TOKENS {
                let token = s.unit(P1, lane).expect("a token");
                assert!(has(&s, &token, KeywordKind::Pierce) && !has(&s, &token, KeywordKind::Trample));
            }
            s.state_mut().players.p1.auto_end_turn = Some(false);
            s.state_mut().players.p2.auto_end_turn = Some(false);
            s.end_turn();
            s.end_turn();
            let calls = added_calls(&s);
            assert_eq!(calls.len(), 1);
            assert!(calls[0].radiant);
        }

        const ANSWER_BOUND: usize = 200;
        const LOOP_GAMES: u32 = 40;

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

        #[test]
        fn r28_the_recast_casts_a_base_form() {
            let cursor =
                cursor_where(SEED, |at| rolled_names(SEED, at, true).last() == Some(&"recast"));
            let s = chaos_in(SEED, cursor, side(true, json!([])), json!({ "hand": [VANILLA] }));
            let cast: Vec<Value> = events_of(&s, "cardPlayed").into_iter().skip(1).collect();
            assert!(!cast.is_empty());
            assert_ne!(cast[0]["radiant"], json!(true));
        }
    }
}
