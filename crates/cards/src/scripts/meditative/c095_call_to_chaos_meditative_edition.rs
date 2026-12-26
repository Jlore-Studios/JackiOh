//! M #95 Call to Chaos (Meditative Edition) (SPEC §8.8 row 95, §2.5, R28, R87, R423, R436, R1240–R1244,
//! R2200004, R3135001, R4440004, R113, R23, R77, R102, R469, R57, R4285005, R470, R1242, R380, R60, R5700054,
//! R387, R1421, R124, R4154305, R64, R1420, R1, R1243, R13, R747, R11, R4, R177, R440, R458, R1241). Core
//! #95's subsystem (`subsystems::call_to_chaos`) with this edition's table (`CHAOS_MED_EFFECTS`): the roll,
//! the announcement (R436), the chain cap counting every edition's casts (R28, R1240) and the Radiant's list
//! order (R423) are the one rule the editions share. The face is passed explicitly, as C+ #73's file does.
//! The fuse, Armor and summon counts (no heal since #5700) are the engine's `config.rs` numbers, so no old
//! script is kept for them (R3135001, R767000); `script_v0_6_6h` and `script_v0_6_7k` roll the engine's older
//! tables (`CHAOS_MED_EFFECTS_V0_6_6H`, `_V0_6_7K`, R767000), as `script_before_5700`.

use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-095";

/// The card rolling `table`: one entry on the base face, three different ones in list order on the
/// Radiant face (R423).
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
    rolling(subsystems::CHAOS_MED_EFFECTS)
}

pub fn script_before_5700() -> CardScripts {
    rolling(subsystems::CHAOS_MED_EFFECTS_BEFORE_5700)
}

/// R767000, R4285005: what it rolled after v0.6.6h through v0.6.7k (free cards at (0), Armor and heal 4).
pub fn script_v0_6_7k() -> CardScripts {
    rolling(subsystems::CHAOS_MED_EFFECTS_V0_6_7K)
}

/// R767000, R4154305: what it rolled through v0.6.6h (Armor and heal 5).
pub fn script_v0_6_6h() -> CardScripts {
    rolling(subsystems::CHAOS_MED_EFFECTS_V0_6_6H)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const CORE_CHAOS: &str = "core-095";
    const PLUS_CHAOS: &str = "classicplus-073";
    /// The Call to Chaos pool of the sets that ship, in catalog order (R1240, R1420, R2200004),
    /// Vainglorious's two since its release (R8144000).
    const EDITIONS: [&str; 10] = [
        CORE_CHAOS,
        PLUS_CHAOS,
        ID,
        "stinkyscape-150",
        "stinkyscape-151",
        "traininggrounds-039",
        "stinkyscapeplus-142",
        "felinorsvshumans-100",
        "vainglorious-192",
        "vainglorious-193",
    ];
    /// The Prime tokens of the sets that ship (R1421, R4440004), Vainglorious's since its release
    /// (R8144000).
    const PRIME_TOKENS: [&str; 14] = [
        "classicplus-038-1",
        "classicplus-046-1",
        "meditative-045-1",
        "meditative-049-1",
        "meditative-091-1",
        "meditativeplus-016-1",
        "stinkyscape-147-1",
        "stinkyscapeplus-004-1",
        "felinorsvshumans-074-1",
        "felinorsvshumans-078-1",
        "felinorsvshumans-098-1",
        "vainglorious-079-1",
        "vainglorious-080-1",
        "vainglorious-080-2",
    ];
    const JADE_BEAUTY: &str = "meditative-039-5";
    const GOLEM: &str = "meditative-095-1";
    const TIMMY: &str = "stand-in (1) 3/3 Rush, First Strike R6/6 Charge, First Strike";
    const BEAR: &str = "core-060"; // Bear Honeypot: a Trap

    const SEED: &str = "chaos-meditative";
    const ORDER_SWEEP: u32 = 800;

    fn rolled_names(seed: &str, cursor: u32, radiant: bool) -> Vec<&'static str> {
        let mut rng = Rng::new(seed, cursor);
        subsystems::roll_chaos_effects(&mut rng, radiant, Some(subsystems::CHAOS_MED_EFFECTS))
            .iter()
            .map(|effect| effect.name)
            .collect()
    }

    fn cursor_for(name: &str) -> u32 {
        cursor_where(SEED, |cursor| rolled_names(SEED, cursor, false).first() == Some(&name))
    }

    fn radiant_cursor_where(accept: impl Fn(&[&str]) -> bool) -> u32 {
        cursor_where(SEED, |cursor| accept(&rolled_names(SEED, cursor, true)))
    }

    fn label_of(name: &str) -> &'static str {
        subsystems::CHAOS_MED_EFFECTS
            .iter()
            .find(|entry| entry.name == name)
            .map(|entry| entry.label)
            .unwrap_or_else(|| panic!("no entry {name}"))
    }

    fn side(radiant: bool, extra: Value) -> Value {
        let mut hand = vec![json!(card_spec(ID, radiant)), json!(VANILLA)];
        if let Value::Array(more) = extra {
            hand.extend(more);
        }
        json!({ "hand": hand, "mana": 8 })
    }

    fn chaos_at(cursor: u32, p1: Value, p2: Value) -> Scenario {
        let mut s = scenario(json!({ "seed": SEED, "p1": p1, "p2": p2 }));
        s.state_mut().rng_cursor = cursor;
        s.play(ID, json!({}));
        s
    }

    fn chaos(entry: &str, p1: Value, p2: Value) -> Scenario {
        chaos_at(cursor_for(entry), p1, p2)
    }

    // Differs from Scenario::events_of: the events as JSON (`Vec<Value>`), not typed `GameEvent`s.
    fn events_of(s: &Scenario, kind: &str) -> Vec<Value> {
        s.events()
            .iter()
            .filter(|event| event.event_type().as_str() == kind)
            .map(js)
            .collect()
    }

    fn types_of(s: &Scenario) -> Vec<&'static str> {
        s.events()
            .iter()
            .map(|event| event.event_type().as_str())
            .collect()
    }

    fn index_of(order: &[&str], kind: &str) -> usize {
        order
            .iter()
            .position(|entry| *entry == kind)
            .unwrap_or_else(|| panic!("no {kind} event"))
    }

    fn added_to(s: &Scenario) -> Vec<CardInstance> {
        let ids: Vec<String> = events_of(s, "addedToHand")
            .iter()
            .filter_map(|event| event["instanceId"].as_str().map(str::to_string))
            .collect();
        s.hand(P1)
            .into_iter()
            .filter(|card| ids.contains(&card.id))
            .collect()
    }

    fn cost_of(s: &Scenario, card: &CardInstance) -> i32 {
        jackioh_engine::mana::effective_cost(s.state(), card, Default::default())
    }

    fn last_of(s: &Scenario, kind: &str) -> Vec<Value> {
        s.last_events()
            .iter()
            .filter(|event| event.event_type().as_str() == kind)
            .map(js)
            .collect()
    }

    fn casts(s: &Scenario) -> Vec<String> {
        last_of(s, "cardPlayed")
            .iter()
            .filter_map(|event| event["defId"].as_str().map(str::to_string))
            .collect()
    }

    #[test]
    fn r436_each_entry_s_label_is_a_clause_of_the_card_s_printed_list_in_the_printed_order() {
        crate::register_all();
        let def = crate::card_def(ID);
        for text in [def.base.text.to_lowercase(), def.radiant.text.to_lowercase()] {
            let mut from = 0;
            for entry in subsystems::CHAOS_MED_EFFECTS {
                let label = entry.label.to_lowercase();
                let at = text[from..].find(&label).map(|at| at + from);
                assert!(at.is_some(), "{}", entry.label);
                from = at.unwrap_or(from) + label.len();
            }
        }
        assert_eq!(subsystems::CHAOS_MED_EFFECTS.len(), 10);
    }

    #[test]
    fn r3135001_r4285005_r5700054_the_tuned_modes_name_their_new_numbers_and_the_others_keep_theirs() {
        crate::register_all();
        let labels: Vec<&str> = subsystems::CHAOS_MED_EFFECTS.iter().map(|entry| entry.label).collect();
        assert_eq!(
            labels,
            vec![
                "Fuse your hand into one card and add 1 copy of it to your hand, both of which cost (1)",
                "Add 2 random CN cards to your hand, which cost (0)",
                "Add 2 random Prime cards to your hand",
                "Your hero gains 10 Armor",
                "Summon a Jade Beauty",
                "Summon 2 random Acclaimed cards",
                "Bounce every enemy permanent, then Nerf each card bounced",
                "Summon a CN Golem",
                "For the rest of the game, at the start of each of your turns, cast a random Call to Chaos",
                "Cast a random Call to Chaos",
            ]
        );
        assert_eq!((CHAOS_MED_FUSE_COPIES, CHAOS_MED_HERO_ARMOR, CHAOS_MED_ACCLAIMED), (1, 10, 2));
        assert_eq!((CHAOS_MED_CN_CARDS, CHAOS_MED_PRIME_CARDS, CHAOS_MED_NERFS, CALL_TO_CHAOS_ETERNAL_CAP), (2, 2, 1, 3));
        assert_eq!((CHAOS_MED_COST, CHAOS_MED_CN_COST), (1, 0));
        let def = crate::card_def(ID);
        for text in [&def.base.text, &def.radiant.text] {
            assert!(text.contains("add 1 copy of it") && text.contains("both of which cost (1)"), "{text}");
            assert!(text.contains("hero gains 10 Armor;") && text.contains("summon 2 random Acclaimed"), "{text}");
            assert!(text.contains("CN cards to your hand, which cost (0)") && !text.contains("heal"), "{text}");
        }
    }

    #[test]
    fn r767000_r5700054_the_script_kept_from_before_issue_5700_rolls_the_old_table() {
        crate::register_all();
        let labels: Vec<&str> = subsystems::CHAOS_MED_EFFECTS_BEFORE_5700.iter().map(|entry| entry.label).collect();
        assert_eq!(labels[1..4], [
            "Add 2 random CN cards to your hand, which cost (1)",
            "Add 2 random Prime cards to your hand, which cost (1)",
            "Your hero gains 3 Armor and you heal it 3",
        ]);
        crate::under_kept(ID, script_before_5700(), || {
            let mut p1 = side(false, json!([]));
            p1["health"] = json!(20);
            let mut s = chaos("armor", p1, json!({ "hand": [VANILLA] }));
            s.expect_health(P1, 20 + 3);
            assert_eq!(s.state().players.p1.hero.armor, 3);
            for entry in ["cn", "prime"] {
                let s = chaos(entry, side(false, json!([])), json!({ "hand": [VANILLA] }));
                assert!(added_to(&s).iter().all(|card| cost_of(&s, card) == 1), "{entry}");
            }
        });
    }

    /// R767000, R4285005: the v0.6.7k script rolls its then table (entries 1 to 3 at (0), entry 4 at 4
    /// Armor and a heal of 4), under the same names in the same order.
    #[test]
    fn r767000_r4285005_the_script_kept_for_v0_6_7k_rolls_the_old_table() {
        crate::register_all();
        let names = |table: &[subsystems::ChaosEffectDef]| -> Vec<&'static str> {
            table.iter().map(|entry| entry.name).collect()
        };
        assert_eq!(names(subsystems::CHAOS_MED_EFFECTS_V0_6_7K), names(subsystems::CHAOS_MED_EFFECTS));
        for (old, new) in subsystems::CHAOS_MED_EFFECTS_V0_6_7K.iter().zip(subsystems::CHAOS_MED_EFFECTS_BEFORE_5700) {
            match old.name {
                "fuse" | "cn" | "prime" => assert_eq!(old.label, new.label.replace("(1)", "(0)")),
                "armor" => assert_eq!(old.label, "Your hero gains 4 Armor and you heal it 4"),
                _ => assert_eq!(old.label, new.label),
            }
        }
        assert_eq!(
            (CHAOS_MED_COST_V0_6_7K, CHAOS_MED_HERO_ARMOR_V0_6_7K, CHAOS_MED_HEAL_V0_6_7K),
            (0, 4, 4)
        );
        crate::under_kept(ID, script_v0_6_7k(), || {
            let mut p1 = side(false, json!([]));
            p1["health"] = json!(20);
            let mut s = chaos("armor", p1, json!({ "hand": [VANILLA] }));
            s.expect_health(P1, 20 + 4);
            assert_eq!(s.state().players.p1.hero.armor, 4);
            for entry in ["cn", "prime"] {
                let s = chaos(entry, side(false, json!([])), json!({ "hand": [VANILLA] }));
                let added = added_to(&s);
                assert_eq!(added.len(), 2, "{entry}");
                for card in &added {
                    assert_eq!(cost_of(&s, card), 0, "{entry}");
                }
            }
            let s = chaos("fuse", side(false, json!([])), json!({ "hand": [VANILLA] }));
            for card in &s.hand(P1) {
                assert_eq!(cost_of(&s, card), 0);
            }
        });
    }

    /// R767000, R4154305: the v0.6.6h script rolls its then table (entry 4 at 5 Armor and a heal of 5).
    #[test]
    fn r767000_r4154305_the_script_kept_for_v0_6_6h_gives_5_armor_and_heals_5() {
        crate::register_all();
        let names = |table: &[subsystems::ChaosEffectDef]| -> Vec<&'static str> {
            table.iter().map(|entry| entry.name).collect()
        };
        assert_eq!(names(subsystems::CHAOS_MED_EFFECTS_V0_6_6H), names(subsystems::CHAOS_MED_EFFECTS));
        for (old, kept) in subsystems::CHAOS_MED_EFFECTS_V0_6_6H.iter().zip(subsystems::CHAOS_MED_EFFECTS_V0_6_7K) {
            if old.name == "armor" {
                assert_eq!(old.label, "Your hero gains 5 Armor and you heal it 5");
            } else {
                assert_eq!(old.label, kept.label);
            }
        }
        assert_eq!((CHAOS_MED_HERO_ARMOR_V0_6_6H, CHAOS_MED_HEAL_V0_6_6H), (5, 5));
        crate::under_kept(ID, script_v0_6_6h(), || {
            let mut p1 = side(false, json!([]));
            p1["health"] = json!(20);
            let mut s = chaos("armor", p1, json!({ "hand": [VANILLA] }));
            s.expect_health(P1, 20 + 5);
            assert_eq!(s.state().players.p1.hero.armor, 5);
        });
    }

    mod base {
        use super::*;

        #[test]
        fn r436_both_players_read_the_rolled_clause() {
            crate::register_all();
            let mut s = chaos("cn", side(false, json!([])), json!({ "hand": [VANILLA] }));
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
                assert_eq!(rolled[0]["effects"], json!([label_of("cn")]));
            }
            let theirs = serde_json::to_string(&s.view(P2)).unwrap_or_default();
            for card in added_to(&s) {
                assert!(!theirs.contains(&card.id));
            }
            s.expect_in_zone(ID, "graveyard");
        }

        #[test]
        fn r1242_r3135001_entry_fuse_keeps_immutable_cards_and_hides_the_fusion() {
            crate::register_all();
            let s = chaos(
                "fuse",
                side(false, json!([TIMMY, card_spec(MENACE, true)])),
                json!({ "hand": [VANILLA] }),
            );
            let hand = s.hand(P1);
            assert_eq!(events_of(&s, "fused").len(), 1);
            assert_eq!(hand.len(), 3);
            assert_eq!(hand[0].def_id, MENACE);
            assert_eq!(cost_of(&s, &hand[0]), 3);
            let fusion = hand[1].def_id.clone();
            assert!(s.state().transient_defs.contains_key(&fusion));
            for card in &hand[1..] {
                assert_eq!(card.def_id, fusion);
                assert_eq!(card.cost_override, Some(CHAOS_MED_COST));
                assert_eq!(cost_of(&s, card), CHAOS_MED_COST);
            }
            assert!(
                !hand
                    .iter()
                    .any(|card| card.def_id == VANILLA || card.def_id == TIMMY)
            );
            // R470: a hand's fusion is hidden as the hand is.
            let theirs = serde_json::to_string(&s.view(P2)).unwrap_or_default();
            assert!(!theirs.contains(&fusion));
            assert_eq!(js(&s.view(P2).opponent.hand), json!({ "count": hand.len() }));
        }

        #[test]
        fn r1242_r3135001_entry_fuse_one_card_takes_the_copy() {
            crate::register_all();
            let s = chaos("fuse", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let hand = s.hand(P1);
            assert!(events_of(&s, "fused").is_empty());
            assert_eq!(hand.len(), 2);
            for card in &hand {
                assert_eq!(card.def_id, VANILLA);
                assert_eq!(cost_of(&s, card), CHAOS_MED_COST);
            }
        }

        #[test]
        fn r4285005_r5700054_entry_cn_adds_two_cn_cards_at_0() {
            crate::register_all();
            let s = chaos("cn", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let added = added_to(&s);
            assert_eq!(added.len() as i32, CHAOS_MED_CN_CARDS);
            for card in &added {
                let def = crate::card_def(&card.def_id);
                assert!(def.tags.contains(&Tag::Cn));
                assert!(!def.token);
                // R380, R1420: CN cards of every set that ships, the Meditative set's included.
                assert!(SHIPPED_SETS.contains(&def.set));
                assert_eq!(cost_of(&s, card), CHAOS_MED_CN_COST);
            }
        }

        #[test]
        fn r1421_r5700054_entry_prime_adds_two_prime_tokens_at_their_own_cost() {
            crate::register_all();
            let s = chaos("prime", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let added = added_to(&s);
            assert_eq!(added.len() as i32, CHAOS_MED_PRIME_CARDS);
            for card in &added {
                let def = crate::card_def(&card.def_id);
                assert!(def.tags.contains(&Tag::Prime));
                assert!(def.token);
                assert!(PRIME_TOKENS.contains(&card.def_id.as_str()), "{}", card.def_id);
                assert_eq!(card.cost_override, None);
                assert_eq!(cost_of(&s, card), jackioh_engine::mana::printed_cost(s.state(), card));
            }
        }

        #[test]
        fn r5700054_entry_armor_gives_10_armor_and_heals_nothing() {
            crate::register_all();
            let mut p1 = side(false, json!([]));
            p1["health"] = json!(20);
            let mut s = chaos("armor", p1, json!({ "hand": [VANILLA] }));
            s.expect_health(P1, 20);
            assert!(events_of(&s, "healed").is_empty());
            assert_eq!(s.state().players.p1.hero.armor, 10);
            assert_eq!(s.state().players.p2.hero.armor, 0);
        }

        #[test]
        fn entry_jade_summons_a_base_jade_beauty() {
            crate::register_all();
            let s = chaos("jade", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let jade = s.unit(P1, 1);
            assert_eq!(jade.as_ref().map(|unit| unit.def_id.as_str()), Some(JADE_BEAUTY));
            assert!(!jade.is_some_and(|unit| unit.radiant));
        }

        #[test]
        fn r1243_r3135001_entry_acclaimed_summons_two_acclaimed_permanents() {
            crate::register_all();
            let s = chaos("acclaimed", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let summoned = events_of(&s, "summoned");
            assert_eq!(summoned.len(), 2);
            for event in &summoned {
                let def = crate::card_def(event["defId"].as_str().unwrap_or(""));
                assert!(def.tags.contains(&Tag::Acclaimed));
                assert!(!def.token);
                assert_ne!(def.type_, CardType::Spell);
            }
            assert_eq!((1..=5).filter(|lane| s.unit(P1, *lane).is_some()).count(), 2);
        }

        #[test]
        fn r1244_entry_bounce_nerfs_each_bounced_card_once() {
            crate::register_all();
            let s = chaos(
                "bounce",
                {
                    let mut p1 = side(false, json!([]));
                    p1["field"] = json!([TIMMY]);
                    p1
                },
                json!({ "hand": [MENACE], "field": [VANILLA], "backrow": [{ "def": BEAR, "faceUp": false }] }),
            );
            assert!(s.unit(P2, 1).is_none() && s.backrow(P2, 1).is_none());
            assert_eq!(s.unit(P1, 1).map(|unit| unit.def_id), Some(TIMMY.to_string()));
            let theirs = s.hand(P2);
            let bounced: Vec<String> = theirs
                .iter()
                .filter(|card| card.def_id != MENACE)
                .map(|card| card.id.clone())
                .collect();
            assert_eq!(bounced.len(), 2);
            let degraded: Vec<String> = events_of(&s, "degraded")
                .iter()
                .filter_map(|event| event["instanceId"].as_str().map(str::to_string))
                .collect();
            for id in &bounced {
                assert_eq!(
                    degraded.iter().filter(|each| *each == id).count() as i32,
                    CHAOS_MED_NERFS
                );
            }
            // The card already in their hand is not Nerfed, and the Nerfs in their hand are hidden from you.
            assert_eq!(degraded.len(), bounced.len());
            let mine = serde_json::to_string(&s.view(P1).events).unwrap_or_default();
            assert!(bounced.iter().all(|id| !mine.contains(id.as_str())));
        }

        #[test]
        fn entry_golem_summons_a_cn_golem() {
            crate::register_all();
            let mut s = chaos("golem", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let golem = s.unit(P1, 1).expect("a Golem");
            assert_eq!(golem.def_id, GOLEM);
            s.expect_stats(golem.id.as_str(), json!({ "attack": 8, "health": 8 }));
        }

        #[test]
        fn r1241_entry_eternal_casts_a_call_from_the_next_start_of_turn() {
            crate::register_all();
            let mut s = chaos("eternal", side(false, json!([])), json!({ "hand": [VANILLA] }));
            assert_eq!(subsystems::eternal_effects_held(s.state(), P1), 1);
            assert_eq!(casts(&s), vec![ID.to_string()]);
            s.state_mut().players.p1.auto_end_turn = Some(false);
            s.state_mut().players.p2.auto_end_turn = Some(false);
            s.end_turn();
            assert!(casts(&s).is_empty());
            // The caster's next start of turn casts one Call to Chaos of a set that ships (R1420).
            s.end_turn();
            let cast = casts(&s);
            assert!(!cast.is_empty());
            assert!(EDITIONS.contains(&cast[0].as_str()), "{}", cast[0]);
            assert_eq!(last_of(&s, "cardPlayed")[0]["costPaid"], json!(0));
            assert_eq!(subsystems::eternal_effects_held(s.state(), P1), 1);
        }

        #[test]
        fn r1241_a_fourth_eternal_roll_does_nothing() {
            crate::register_all();
            let cursor = cursor_for("eternal");
            let mut s = scenario(json!({
                "seed": SEED,
                "p1": { "hand": [ID, ID, ID, ID, VANILLA], "mana": 20 },
                "p2": { "hand": [VANILLA] }
            }));
            for held in 1..=CALL_TO_CHAOS_ETERNAL_CAP + 1 {
                s.state_mut().rng_cursor = cursor;
                s.play(ID, json!({}));
                assert_eq!(
                    last_of(&s, "chaosRolled")[0]["effects"],
                    json!([label_of("eternal")])
                );
                assert_eq!(
                    subsystems::eternal_effects_held(s.state(), P1),
                    held.min(CALL_TO_CHAOS_ETERNAL_CAP)
                );
            }
            assert_eq!(
                s.pile(P1, "graveyard")
                    .iter()
                    .filter(|card| card.def_id == ID)
                    .count(),
                4
            );
        }

        #[test]
        fn r1240_entry_recast_casts_a_shipped_edition() {
            crate::register_all();
            let mut editions: Vec<String> = Vec::new();
            // A recast's edition is a roll of the pool, which a joining card moves: eight games, and on
            // until one casts this edition.
            for n in 0..SEED_SEARCH_BOUND {
                if n >= 8 && editions.iter().any(|id| id == ID) {
                    break;
                }
                let game_seed = format!("{SEED}-{n}");
                let mut s = scenario(json!({
                    "seed": game_seed,
                    "p1": side(false, json!([])),
                    "p2": { "hand": [VANILLA] }
                }));
                let id = s.card(ID).id.clone();
                if let Some(card) = find_instance_mut(s.state_mut(), &id) {
                    card.memory.insert(
                        subsystems::CHAOS_CHAIN_KEY.to_string(),
                        json!(CALL_TO_CHAOS_CHAIN_CAP - 1),
                    );
                }
                let cursor = cursor_where(&game_seed, |at| {
                    rolled_names(&game_seed, at, false).first() == Some(&"recast")
                });
                s.state_mut().rng_cursor = cursor;
                s.play(ID, json!({}));
                let cast: Vec<Value> = events_of(&s, "cardPlayed").into_iter().skip(1).collect();
                assert_eq!(cast.len(), 1);
                assert_eq!(cast[0]["costPaid"], json!(0));
                editions.push(cast[0]["defId"].as_str().unwrap_or("").to_string());
            }
            assert!(editions.iter().all(|id| EDITIONS.contains(&id.as_str())), "{editions:?}");
            assert!(editions.iter().any(|id| id == ID), "{editions:?}");
        }

        #[test]
        fn r1240_once_its_set_ships_the_pool_holds_this_card() {
            crate::register_all();
            // No preview: the Meditative set ships (R1420), so the pool holds every edition, in catalog
            // order. Read unrotated (#3117): this tests content and order.
            let shipped: Vec<String> = jackioh_engine::testkit::with_pool_shift(0, || {
                jackioh_engine::catalog::query(&json_as(json!({ "tags": ["Call to Chaos"] })))
            })
            .iter()
            .map(|def| def.id.clone())
            .collect();
            assert_eq!(shipped, EDITIONS.map(String::from).to_vec());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5700054_its_cn_prime_and_armor_entries_add_cn_cards_at_0_prime_cards_at_their_cost_and_10_armor() {
            crate::register_all();
            let cursor = radiant_cursor_where(|names| names == ["cn", "prime", "armor"]);
            let s = chaos_at(cursor, side(true, json!([])), json!({ "hand": [VANILLA] }));
            let added = added_to(&s);
            assert_eq!(added.len() as i32, CHAOS_MED_CN_CARDS + CHAOS_MED_PRIME_CARDS);
            for card in &added {
                let def = crate::card_def(&card.def_id);
                let printed = jackioh_engine::mana::printed_cost(s.state(), card);
                let want = if def.tags.contains(&Tag::Cn) { CHAOS_MED_CN_COST } else { printed };
                assert_eq!(cost_of(&s, card), want, "{}", card.def_id);
            }
            assert_eq!(s.state().players.p1.hero.armor, 10);
            assert!(events_of(&s, "healed").is_empty());
        }

        #[test]
        fn r423_three_different_entries_in_list_order() {
            crate::register_all();
            let cursor = radiant_cursor_where(|names| names == ["cn", "armor", "golem"]);
            let s = chaos_at(cursor, side(true, json!([])), json!({ "hand": [VANILLA] }));
            assert_eq!(
                events_of(&s, "chaosRolled")[0]["effects"],
                json!([label_of("cn"), label_of("armor"), label_of("golem")])
            );
            let types = types_of(&s);
            assert!(index_of(&types, "addedToHand") < index_of(&types, "summoned"));
            assert_eq!(added_to(&s).len() as i32, CHAOS_MED_CN_CARDS);
            assert_eq!(s.state().players.p1.hero.armor, CHAOS_MED_HERO_ARMOR);
            assert_eq!(s.unit(P1, 1).map(|unit| unit.def_id), Some(GOLEM.to_string()));
            let order: Vec<&str> = subsystems::CHAOS_MED_EFFECTS
                .iter()
                .map(|entry| entry.name)
                .collect();
            for at in 0..ORDER_SWEEP {
                let names = rolled_names(SEED, at, true);
                assert_eq!(names.len(), 3);
                let places: Vec<usize> = names
                    .iter()
                    .map(|name| order.iter().position(|each| each == name).unwrap_or(usize::MAX))
                    .collect();
                assert!(places.windows(2).all(|pair| pair[0] < pair[1]), "{names:?}");
            }
        }
    }
}
