//! B3.4 rule 5, R277, R482: numbers Degrade/Upgrade move are declared as `params` (docs/classic-sets.md
//! B6–B7, B8).

use indexmap::{IndexMap, IndexSet};
use jackioh_cards::{CATALOG, card_def};
use jackioh_engine::{CardDef, FaceKind, ParamBetter, SetName, Tag, fill_params, param_placeholders};
use serde_json::{Value, json};

fn entries() -> Vec<&'static CardDef> {
    CATALOG.values().collect()
}

fn filled_with(card: &CardDef, face: FaceKind, key: &str, value: i32) -> String {
    let values: IndexMap<String, i32> = [(key.to_string(), value)].into_iter().collect();
    fill_params(card, face, Some(&values))
}

fn matches_object(actual: &Value, expected: &Value) -> bool {
    match (actual.as_object(), expected.as_object()) {
        (Some(actual), Some(expected)) => expected.iter().all(|(key, value)| actual.get(key) == Some(value)),
        _ => false,
    }
}

fn first_param(id: &str) -> Value {
    let def = card_def(id);
    let first = def.params.as_ref().and_then(|params| params.first());
    serde_json::to_value(first).expect("a Param serializes")
}

/// Whether `text` writes `{key}`, in either of its forms.
fn writes(text: &str, key: &str) -> bool {
    param_placeholders(text).iter().any(|placeholder| placeholder.key == key)
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Modifiers between a count and its noun; named so Stratos never matches.
const COUNT_MODIFIERS: &[&str] =
    &["random", "other", "Radiant", "Rare", "Epic", "Legendary", "Common", "CN", "Metal", "most expensive"];

/// `\b<number> <noun>\b` for a number `accept` takes and a noun of `nouns` (the hand-written form of
/// R482's last check's two regexes; no regex crate; modifiers in `COUNT_MODIFIERS`). A number after
/// a slash is a stat pair's health ("random 1/1 Units"), never a count.
fn number_then_noun(text: &str, accept: impl Fn(&str) -> bool, nouns: &[&str]) -> bool {
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if !bytes[at].is_ascii_digit() || (at > 0 && (is_word(bytes[at - 1]) || bytes[at - 1] == b'/')) {
            at += 1;
            continue;
        }
        let mut end = at;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
        if accept(&text[at..end]) && bytes.get(end) == Some(&b' ') {
            let mut rest = &text[end + 1..];
            loop {
                let next = COUNT_MODIFIERS
                    .iter()
                    .find_map(|modifier| rest.strip_prefix(modifier).filter(|after| after.starts_with(' ')));
                match next {
                    Some(after) => rest = &after[1..],
                    None => break,
                }
            }
            for noun in nouns {
                if let Some(after) = rest.strip_prefix(noun)
                    && !after.bytes().next().is_some_and(is_word)
                {
                    return true;
                }
            }
        }
        at = end;
    }
    false
}

fn one_with_a_plural(text: &str) -> bool {
    number_then_noun(
        text,
        |n| n == "1",
        &[
            "cards",
            "times",
            "Plague Counters",
            "Units",
            "Spells",
            "Weapons",
            "Crawlers",
            "Scraps",
            "permanents",
        ],
    )
}

fn many_with_a_singular(text: &str) -> bool {
    number_then_noun(
        text,
        |n| (n.len() == 1 && ('2'..='9').contains(&n.chars().next().unwrap_or('0'))) || n.len() >= 2,
        &["card", "time", "Plague Counter", "Unit", "Spell", "Weapon", "Crawler", "Scrap", "permanent"],
    )
}

mod b3_4_params_the_numbers_a_card_declares {
    use super::*;

    #[test]
    fn fills_each_face_s_text_with_its_own_printed_values() {
        let heal = card_def("classic-003");
        assert_eq!(heal.base.text, "Heal a target {heal}.");
        assert_eq!(fill_params(&heal, FaceKind::Base, None), "Heal a target 9.");
        assert_eq!(fill_params(&heal, FaceKind::Radiant, None), "Heal a target 18.");
    }

    #[test]
    fn fills_an_instance_s_current_values_when_given_and_leaves_a_text_without_params_alone() {
        let flame = card_def("classic-016");
        assert_eq!(filled_with(&flame, FaceKind::Base, "damage", 5), "Trample\nDeal 5 damage.");
        let none: IndexMap<String, i32> = IndexMap::new();
        assert_eq!(fill_params(&flame, FaceKind::Radiant, Some(&none)), "Trample\nDeal 8 damage.");
        let vanilla = card_def("core-008");
        assert!(vanilla.params.is_none());
        assert_eq!(fill_params(&vanilla, FaceKind::Base, None), vanilla.base.text);
    }

    #[test]
    fn r482_declares_every_placeholder_a_text_writes_and_writes_every_param_it_declares() {
        let mut wrong: Vec<String> = Vec::new();
        for card in entries() {
            let declared = card.params.clone().unwrap_or_default();
            let keys: IndexSet<String> = declared.iter().map(|param| param.key.clone()).collect();
            let written: IndexSet<String> = [&card.base.text, &card.radiant.text]
                .into_iter()
                .flat_map(|text| param_placeholders(text).into_iter().map(|placeholder| placeholder.key))
                .collect();
            for key in &written {
                if !keys.contains(key) {
                    wrong.push(format!("{}: {{{key}}} is not declared", card.id));
                }
            }
            for key in &keys {
                if !written.contains(key) {
                    wrong.push(format!("{}: param {key} is written in neither face", card.id));
                }
            }
            if keys.len() != declared.len() {
                wrong.push(format!("{}: repeats a key", card.id));
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
    }

    #[test]
    fn keeps_every_value_inside_its_bounds_with_a_direction_and_a_positive_step() {
        let mut wrong: Vec<String> = Vec::new();
        for card in entries() {
            for param in card.params.iter().flatten() {
                let at = format!("{} {}", card.id, param.key);
                if param.better != ParamBetter::Up && param.better != ParamBetter::Down {
                    wrong.push(format!("{at}: better"));
                }
                if let Some(step) = param.step
                    && step <= 0
                {
                    wrong.push(format!("{at}: step"));
                }
                for value in [param.base, param.radiant] {
                    if let Some(min) = param.min
                        && value < min
                    {
                        wrong.push(format!("{at}: {value} < min {min}"));
                    }
                    if let Some(max) = param.max
                        && value > max
                    {
                        wrong.push(format!("{at}: {value} > max {max}"));
                    }
                }
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
    }

    #[test]
    fn r482_reads_the_numbers_lines_as_the_brief_writes_them_on_cards_that_show_one_of_each_kind() {
        // A Radiant-only number: Bread and Butter's multiplier exists on its Radiant face only, so it
        // is tuned there alone (R824000).
        let multiplier = card_def("core-018")
            .params
            .into_iter()
            .flatten()
            .find(|param| param.key == "multiplier")
            .expect("Bread and Butter declares its multiplier");
        assert_eq!(
            serde_json::to_value(&multiplier).expect("params serialize"),
            json!({ "key": "multiplier", "base": 1, "radiant": 3, "better": "up", "step": 1, "min": 1, "tunedOn": "radiant" })
        );
        assert!(!card_def("core-018").base.text.contains("{multiplier}"));
        // A base-only number: Cloaked Toe Cracker's discount.
        assert_eq!(
            serde_json::to_value(&card_def("classic-006").params).expect("params serialize"),
            json!([{ "key": "discount", "base": 2, "radiant": 2, "better": "up", "step": 1, "min": 1, "tunedOn": "base" }])
        );
        assert!(!card_def("classic-006").radiant.text.contains("{discount}"));
        assert!(matches_object(
            &first_param("classic-083"),
            &json!({ "key": "damage", "base": 10, "radiant": 20, "step": 2 })
        ));
        assert!(matches_object(
            &first_param("classic-038"),
            &json!({ "key": "plays", "base": 3, "radiant": 2, "better": "down", "min": 2 })
        ));
        // A percentage: step 10, never above 100, at its bound on the Radiant face.
        assert!(matches_object(
            &first_param("core-042"),
            &json!({ "key": "chance", "base": 50, "radiant": 100, "step": 10, "max": 100 })
        ));
    }

    #[test]
    fn r482_never_makes_a_numbered_keyword_an_echo_or_an_activate_count_a_param_the_x_change_tunes_those() {
        let keys = |id: &str| -> Vec<String> {
            card_def(id).params.unwrap_or_default().into_iter().map(|param| param.key).collect()
        };
        assert_eq!(
            serde_json::to_value(&card_def("classicplus-038").base.keywords).expect("keywords serialize"),
            json!([{ "kind": "Spell Damage", "n": 2 }])
        );
        assert_eq!(keys("classicplus-038"), Vec::<String>::new());
        assert_eq!(keys("classicplus-019-1"), Vec::<String>::new());
        assert_eq!(keys("classicplus-074"), vec!["plays".to_string(), "brittleGain".to_string()]);
        assert_eq!(keys("classicplus-076-1"), vec!["damage".to_string()]);
        assert!(card_def("classic-057").params.is_none());
        for card in entries() {
            for param in card.params.iter().flatten() {
                let named_like_a_keyword = ["armor", "lucky", "brittle", "spellDamage", "echo", "activate"]
                    .contains(&param.key.as_str())
                    && card
                        .base
                        .keywords
                        .iter()
                        .any(|keyword| keyword.kind().as_str().to_lowercase() == param.key);
                assert!(!named_like_a_keyword, "{} {}", card.id, param.key);
            }
        }
        // An Activate's use count is its label, which Upgrade and Degrade move through the "Activate"
        // tuning key: a `{param}` there would be a number a Buff moves while the uses stay, so no face prints one.
        for card in entries() {
            for face in [&card.base, &card.radiant] {
                for line in face.text.lines() {
                    // A param standing as the label; one in the effect after it is the effect's own number.
                    let label = line
                        .strip_prefix("Activate")
                        .map(|rest| rest.trim_start().trim_start_matches(':').trim_start())
                        .filter(|rest| rest.starts_with('{'))
                        .and_then(|rest| rest.split_once('}'))
                        .is_some_and(|(_, after)| after.trim_start().starts_with(':'));
                    assert!(!label, "{}: {line}", card.id);
                }
            }
        }
    }

    #[test]
    fn r482_writes_a_count_with_the_words_that_agree_with_it_so_the_text_reads_right_at_every_value() {
        // Pickle: #911 says the discard is random.
        let pickle = card_def("classic-008");
        assert!(pickle.base.text.contains("{discard|random card|random cards}"));
        assert!(fill_params(&pickle, FaceKind::Base, None).contains("they discard 1 random card,"));
        assert!(fill_params(&pickle, FaceKind::Radiant, None).contains("they discard 2 random cards,"));
        assert!(filled_with(&pickle, FaceKind::Base, "discard", 3).contains("they discard 3 random cards,"));
        assert_eq!(
            serde_json::to_value(param_placeholders("Draw {draw|card|cards}, then {damage}."))
                .expect("placeholders serialize"),
            json!([{ "key": "draw", "one": "card", "many": "cards" }, { "key": "damage" }])
        );
        let mut wrong: Vec<String> = Vec::new();
        for card in entries() {
            for param in card.params.iter().flatten() {
                let low = param.min.unwrap_or(1);
                for value in [low, low + param.step.unwrap_or(1), param.base, param.radiant] {
                    for face in [FaceKind::Base, FaceKind::Radiant] {
                        let text = filled_with(card, face, &param.key, value);
                        if one_with_a_plural(&text) {
                            wrong.push(format!("{} {face} at {value}: {text}", card.id));
                        }
                        if many_with_a_singular(&text) {
                            wrong.push(format!("{} {face} at {value}: {text}", card.id));
                        }
                    }
                }
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
    }

    #[test]
    fn r482_declares_no_params_on_the_ten_ai_generated_cards_b8_gives_them_no_numbers_line() {
        // Meditative+ #1.1 Base Camp and #1.2 Spa Day tune their numbers as their §8.9 rows say (R1185000).
        let with_params: Vec<String> = entries()
            .into_iter()
            .filter(|card| {
                card.tags.contains(&Tag::Ai) && card.index.starts_with("T-AI-") && card.params.is_some()
            })
            .map(|card| card.id.clone())
            .collect();
        assert_eq!(with_params, Vec::<String>::new());
    }

    #[test]
    fn the_hand_written_count_checks_read_as_their_regular_expressions() {
        assert!(one_with_a_plural("Draw 1 cards."));
        assert!(!one_with_a_plural("Draw 11 cards."));
        assert!(!one_with_a_plural("Draw 1 card."));
        assert!(many_with_a_singular("Draw 2 card."));
        assert!(many_with_a_singular("Deal 12 time, then"));
        assert!(!many_with_a_singular("Draw 2 cards."));
        assert!(!many_with_a_singular("Draw 1 card."));
        assert!(!many_with_a_singular("Summon 2 Units."));
        assert!(one_with_a_plural("Add 1 random cards."));
        assert!(one_with_a_plural("Discover 1 Rare Weapons;"));
        assert!(!one_with_a_plural("Add 1 random card."));
        assert!(!one_with_a_plural("Summon 1 Stratos."));
    }
}

/// Which declared numbers a Degrade, an Upgrade or KY's Constant reaches (`param_in_reach`): a number
/// only one face prints is tuned on that face alone (R749, R1431, R824000), one that belongs to a
/// power only while the card has that power (R1430).
mod r1430_r1431_the_numbers_a_change_reaches {
    use super::*;
    use jackioh_engine::effects::TuneDirection;
    use jackioh_engine::script::CardScripts;
    use jackioh_engine::testkit::{numbers_on, param_value, step_param, steppable_params};
    use jackioh_engine::{CardType, KeywordKind, ParamTunedOn, PlayerId, has_keyword};
    use std::sync::LazyLock;

    /// B3.4 rule 2: an Immutable card shows no number on either face, though its declared numbers still read:
    /// one that prints the word, an Indestructible Unit (R4353000), or a Field Spell Immutable with its
    /// Indestructible (R9131000).
    fn immutable(card: &jackioh_engine::CardDef) -> bool {
        static SCRIPTS: LazyLock<IndexMap<String, CardScripts>> = LazyLock::new(jackioh_cards::scripts_of);
        let scripts = &SCRIPTS[card.id.as_str()];
        [(&card.base, &scripts.base), (&card.radiant, &scripts.radiant)].into_iter().any(|(face, script)| {
            has_keyword(&face.keywords, KeywordKind::Immutable)
                || has_keyword(&face.keywords, KeywordKind::Indestructible)
                    && (card.type_ == CardType::Unit
                        || script.flags().indestructible_is_immutable == Some(true))
        })
    }

    #[test]
    fn r1431_every_number_only_the_base_face_prints_is_tuned_there_alone_and_reads_printed_on_the_radiant_face()
     {
        let mut base_only: Vec<String> = Vec::new();
        for card in entries() {
            for param in card.params.iter().flatten() {
                let alone = writes(&card.base.text, &param.key) && !writes(&card.radiant.text, &param.key);
                assert_eq!(
                    alone,
                    param.tuned_on == Some(ParamTunedOn::Base),
                    "{} {}: tuned on the base face only exactly when the base face alone prints it",
                    card.id,
                    param.key
                );
                if !alone {
                    continue;
                }
                base_only.push(format!("{} {}", card.id, param.key));
                // #98's Life Tap damage is Life Tap's (R1430): its own test rolls the power first.
                if param.power.is_some() {
                    continue;
                }
                let printed = param.radiant;
                let mut s = super::super::scenario(json!({
                    "p1": { "hand": [{ "def": card.id, "radiant": true }, { "def": card.id }] }
                }));
                let [shining, plain] = [0, 1].map(|at| s.hand(PlayerId::P1)[at].id.clone());
                for direction in [TuneDirection::Upgrade, TuneDirection::Degrade] {
                    let reached = steppable_params(s.state(), s.card(shining.as_str()), direction);
                    assert!(
                        !reached.iter().any(|entry| entry.param.key == param.key),
                        "{} {}: drawn on the Radiant face",
                        card.id,
                        param.key
                    );
                }
                let id = format!("param:{}", param.key);
                let shows = |s: &jackioh_engine::testkit::Scenario, at: &str| {
                    numbers_on(s.state(), s.card(at)).iter().any(|entry| entry.id == id)
                };
                assert!(!shows(&s, &shining), "{} {}", card.id, param.key);
                assert_eq!(shows(&s, &plain), !immutable(card), "{} {}", card.id, param.key);
                for card_id in [&shining, &plain] {
                    step_param(s.card_mut(card_id.as_str()), &param.key, 1);
                }
                let read = |s: &jackioh_engine::testkit::Scenario, at: &str| {
                    param_value(s.state(), Some(s.card(at)), &param.key, Default::default())
                };
                assert_eq!(read(&s, &shining), printed, "{} {}", card.id, param.key);
                assert_ne!(read(&s, &plain), param.base, "{} {}", card.id, param.key);
            }
        }
        // The base face's alone: the numbers of #556 and #1748 (#21's discards, #42's chance, R1748003),
        // C #37's `flashback` (R4154202), and the Meditative set's, which §8.8 tunes "on the base face
        // only": M #14's draws, M #37's surcharge (R1748003), M #49.1's picks, M #76's marks, M #6's
        // bonus (R5347005); M #10's price is gone (R4154211). The held sets join batch by batch
        // (Meditative+, R1178000; Stinkyscape, R1857000; Training Grounds, R2194000, its snapshots'
        // among them, R2195003): each is held to the rule; the pinned lists are the shipped.
        base_only.retain(|entry| {
            !entry.starts_with("meditativeplus-")
                && !entry.starts_with("stinkyscape-")
                && !entry.starts_with("traininggrounds-")
                && !entry.starts_with("stinkyscapeplus-")
                && !entry.starts_with("felinorsvshumans-")
                && !entry.starts_with("stinkyscapeplusplus-")
                && !entry.starts_with("vainglorious-")
        });
        let (meditative, shipped): (Vec<String>, Vec<String>) =
            base_only.into_iter().partition(|entry| entry.starts_with("meditative-"));
        // #2657's Bear Honeypot `tokens`, #3140's C+ #16 `tails`, C #6's `discount`, and C #42's `fewestTokens` (R8341001).
        assert_eq!(shipped.len(), 20, "{shipped:#?}");
        assert_eq!(
            meditative,
            vec![
                "meditative-006 bonus".to_string(),
                "meditative-014 draws".to_string(),
                "meditative-037 surcharge".to_string(),
                "meditative-049-1 picks".to_string(),
                "meditative-076 marks".to_string()
            ]
        );
    }

    #[test]
    fn r824000_every_number_only_the_radiant_face_prints_is_tuned_there_alone_and_reads_printed_on_the_base_face()
     {
        let mut radiant_only: Vec<String> = Vec::new();
        for card in entries() {
            for param in card.params.iter().flatten() {
                let alone = writes(&card.radiant.text, &param.key) && !writes(&card.base.text, &param.key);
                assert_eq!(
                    alone,
                    param.tuned_on == Some(ParamTunedOn::Radiant),
                    "{} {}: tuned on the Radiant face only exactly when the Radiant face alone prints it",
                    card.id,
                    param.key
                );
                if !alone {
                    continue;
                }
                radiant_only.push(format!("{} {}", card.id, param.key));
                let mut s = super::super::scenario(json!({
                    "p1": { "hand": [{ "def": card.id, "radiant": true }, { "def": card.id }] }
                }));
                let [shining, plain] = [0, 1].map(|at| s.hand(PlayerId::P1)[at].id.clone());
                for direction in [TuneDirection::Upgrade, TuneDirection::Degrade] {
                    let reached = steppable_params(s.state(), s.card(plain.as_str()), direction);
                    assert!(
                        !reached.iter().any(|entry| entry.param.key == param.key),
                        "{} {}: drawn on the base face",
                        card.id,
                        param.key
                    );
                }
                let id = format!("param:{}", param.key);
                let shows = |s: &jackioh_engine::testkit::Scenario, at: &str| {
                    numbers_on(s.state(), s.card(at)).iter().any(|entry| entry.id == id)
                };
                assert!(!shows(&s, &plain), "{} {}", card.id, param.key);
                assert_eq!(shows(&s, &shining), !immutable(card), "{} {}", card.id, param.key);
                for card_id in [&shining, &plain] {
                    step_param(s.card_mut(card_id.as_str()), &param.key, 1);
                }
                let read = |s: &jackioh_engine::testkit::Scenario, at: &str| {
                    param_value(s.state(), Some(s.card(at)), &param.key, Default::default())
                };
                assert_eq!(read(&s, &plain), param.base, "{} {}", card.id, param.key);
                assert_ne!(read(&s, &shining), param.radiant, "{} {}", card.id, param.key);
            }
        }
        // Core, Classic and Classic+: the numbers #824 marked and the thirteen before (C #46's and
        // C #54's among them, R749), less those both faces print (C #59's tokens, C #75's draw, C+ #68's
        // `setCost`); C #37's `flashback` is the base face's (R4154201); and the Meditative set's
        // nineteen (R4154207), less M #1's draw (both faces), with M #37's and M #38's `setCost` (R1748003).
        let meditative = radiant_only.iter().filter(|entry| entry.starts_with("meditative-")).count();
        // The held sets (Meditative+, R1178000; Stinkyscape, R1857000; Training Grounds, R2194000;
        // Infinite Assault, R4577000) join the count batch by batch; the pinned counts are the shipped.
        let held = radiant_only
            .iter()
            .filter(|entry| {
                entry.starts_with("meditativeplus-")
                    || entry.starts_with("stinkyscape-")
                    || entry.starts_with("traininggrounds-")
                    || entry.starts_with("stinkyscapeplus-")
                    || entry.starts_with("infiniteassault-")
                    || entry.starts_with("felinorsvshumans-")
                    || entry.starts_with("stinkyscapeplusplus-")
                    || entry.starts_with("vainglorious-")
            })
            .count();
        // #2657's Anti-oneshot Armor `armor`; less M #49.1's `radiants` and C #6's `mana`; M #48's
        // `refresh` joins the Meditative set's (R4665007); less Core #24's `damage` (R5691009) and
        // M #49.1's `viruses` (R5700014).
        assert_eq!((radiant_only.len() - meditative - held, meditative), (40, 19), "{radiant_only:#?}");
    }

    #[test]
    fn r1430_every_number_that_belongs_to_a_power_names_an_activate_ability_its_card_declares_on_both_faces()
    {
        jackioh_cards::register_all();
        let scripts = jackioh_cards::scripts_of();
        let mut owned: Vec<String> = Vec::new();
        for card in entries() {
            for param in card.params.iter().flatten() {
                let Some(power) = param.power.as_deref() else {
                    continue;
                };
                owned.push(format!("{} {}", card.id, param.key));
                let script = scripts.get(&card.id).unwrap_or_else(|| panic!("{} has a script", card.id));
                for face in [&script.base, &script.radiant] {
                    assert!(
                        face.activations.iter().any(|decl| decl.id == power),
                        "{} {}: no Activate ability \"{power}\"",
                        card.id,
                        param.key
                    );
                }
            }
        }
        // Only #98 Heroic Power's numbers belong to a power, all eleven (R3551002).
        assert_eq!(owned.len(), 11, "{owned:#?}");
        assert!(owned.iter().all(|entry| entry.starts_with("core-098 ")), "{owned:#?}");
    }
}

/// R1748003: every number a Spell or a Field Spell prints is a declared `{key}` number, or is fixed
/// for one of the reasons below, each card's reason named here.
mod r1748003_the_numbers_a_spell_or_field_spell_prints {
    use super::*;
    use jackioh_engine::CardType;

    /// A numbered keyword's count (Lucky, Spell Damage, Echo, …), which the X row tunes (R482).
    const KEYWORD: &str = "a numbered keyword's count, which the X row tunes";
    /// A price: a cost a filter or threshold names, a dearer play's price, or a cap on a cost (R65).
    const PRICE: &str = "a price a filter, a threshold, a dearer play or a cap names";
    const ENGINE: &str = "a table the engine holds, not one number the card declares";
    const FORMULA: &str = "a term of a formula, which no step moves as one number";
    const STRUCTURE: &str = "what the card's text is built on, not an amount";
    const TARGETS: &str = "how many cards the play declares";
    /// A number whose better way hangs on the target, so neither a Buff nor a Nerf can move it: a
    /// hero's health set to 13, Malzahar's Recycler's discard, CN Peptides' 50% (R902).
    const EITHER_WAY: &str = "a number whose better way hangs on the target";
    /// An AI generated card's printed number (R482).
    const AI_PRINTED: &str = "an AI generated card's printed number (R482)";
    /// An Immutable card's number (R386).
    const IMMUTABLE: &str = "an Immutable card's number, which nothing tunes";
    const CARD_NAME: &str = "a digit in a card name the text names";
    /// R7783006: a quest's goal, which no tuning reaches.
    const QUEST_GOAL: &str = "a quest's goal, which no tuning reaches";
    /// R8716000: "draw 1" where the face said "draw a card", which no tuning ever reached.
    const PLAIN_DRAW: &str = "a single draw, printed as a card until R8716000 and never tuned";

    const FIXED: &[(&str, &str)] = &[
        ("core-023", KEYWORD),
        // R8364001: PB #10 Sigil Stone's zones to pick.
        ("puzzlebox-010", TARGETS),
        // R5236006: Core #79 Twinspell's Durability 1.
        ("core-079", KEYWORD),
        // R5347003: S+ #61.1 Shawarma Law's Brittle 4.
        ("stinkyscapeplus-061-1", KEYWORD),
        // R2195003: the snapshot of Core #23, TG #49.
        ("traininggrounds-049", KEYWORD),
        ("classic-023", KEYWORD),
        ("classic-057", KEYWORD),
        ("classicplus-025", KEYWORD),
        ("classicplus-036-1", KEYWORD),
        ("classicplus-061", KEYWORD),
        ("classicplus-065", KEYWORD),
        ("classicplus-065-1", KEYWORD),
        ("classicplus-066", KEYWORD),
        ("meditative-036", KEYWORD),
        ("meditative-036", EITHER_WAY),
        ("meditative-054", KEYWORD),
        ("meditativeplus-006", KEYWORD),
        ("stinkyscape-004-2", KEYWORD),
        ("stinkyscape-004-3", KEYWORD),
        ("stinkyscape-009", KEYWORD),
        ("stinkyscape-011-2", KEYWORD),
        ("stinkyscape-023", KEYWORD),
        ("stinkyscape-024", KEYWORD),
        ("stinkyscape-039", KEYWORD),
        ("stinkyscape-047", KEYWORD),
        ("stinkyscape-145", KEYWORD),
        ("stinkyscape-155", KEYWORD),
        ("stinkyscape-157", KEYWORD),
        // R9131014: The Syndicate's Radiant Lucky 2, beside its declared chances.
        ("stinkyscape-164", KEYWORD),
        ("stinkyscape-t-korrelite", KEYWORD),
        ("stinkyscape-t-axnit", KEYWORD),
        ("traininggrounds-010", KEYWORD),
        // R3535001: the held Stinkyscape+ numbered-keyword counts, and #6.2's Temporary 2 (R3566004).
        ("stinkyscapeplus-006-1", KEYWORD),
        ("stinkyscapeplus-006-2", KEYWORD),
        ("stinkyscapeplus-020", KEYWORD),
        ("stinkyscapeplus-055", KEYWORD),
        ("core-042", PRICE),
        ("core-046", PRICE),
        ("core-051", PRICE),
        ("core-059", PRICE),
        ("core-083", PRICE),
        ("core-084", PRICE),
        ("core-087", PRICE),
        ("core-094", PRICE),
        ("classic-004", PRICE),
        ("classic-032", PRICE),
        ("classic-035", PRICE),
        // R3837004: the fallback pool's "(3) or (4)" Cost.
        ("classicplus-029", PRICE),
        ("classicplus-036", PRICE),
        ("classicplus-042-1", PRICE),
        ("classicplus-043", PRICE),
        ("meditative-004", PRICE),
        ("meditative-021", PRICE),
        ("meditative-046", PRICE),
        ("meditative-081", PRICE),
        ("meditativeplus-003", PRICE),
        ("meditativeplus-004", PRICE),
        ("meditativeplus-005", PRICE),
        ("meditativeplus-009", PRICE),
        ("meditativeplus-019", PRICE),
        ("meditativeplus-022", PRICE),
        ("meditativeplus-023", PRICE),
        ("stinkyscape-004", PRICE),
        ("stinkyscape-012-3", PRICE),
        ("stinkyscape-149", PRICE),
        // S #18's and M #7's Tribute 1 (R3535001 lists S+'s Tributes the same way).
        ("stinkyscape-018", PRICE),
        ("meditative-007", PRICE),
        // R8190005: xxFreshJack's Tribute 0.
        ("stinkyscapeplus-t-warhero-token-tag", PRICE),
        // R3535001: the held Stinkyscape+ costs, thresholds and launch prices no Buff or Nerf moves
        // (embiggen lines, Tribute counts; #130 and #131 print no Tribute).
        ("stinkyscapeplus-024", PRICE),
        ("stinkyscapeplus-039", PRICE),
        ("stinkyscapeplus-052", PRICE),
        ("stinkyscapeplus-053", PRICE),
        ("stinkyscapeplus-057", PRICE),
        ("stinkyscapeplus-059", PRICE),
        ("stinkyscapeplus-068", PRICE),
        ("stinkyscapeplus-069-1", PRICE),
        ("stinkyscapeplus-075-1", PRICE),
        // R8846001: S+ #80's 3 weakest Starships and the (1) less mana of Pieces each holds.
        ("stinkyscapeplus-080", STRUCTURE),
        ("stinkyscapeplus-080", PRICE),
        ("stinkyscapeplus-082", PRICE),
        // R4353023: S+ #96's Embiggened price and the cards it adds.
        ("stinkyscapeplus-096", PRICE),
        ("stinkyscapeplus-097", PRICE),
        ("stinkyscapeplus-098", PRICE),
        ("stinkyscapeplus-103", PRICE),
        ("stinkyscapeplus-104", PRICE),
        // R4589000: the held Infinite Assault's numbered-keyword counts and #103's tax (R65).
        ("infiniteassault-098", KEYWORD),
        ("infiniteassault-104", KEYWORD),
        ("infiniteassault-103", PRICE),
        ("stinkyscapeplus-138", PRICE),
        ("stinkyscapeplus-139", PRICE),
        ("stinkyscapeplus-142", PRICE),
        ("stinkyscapeplus-155", PRICE),
        ("stinkyscapeplus-166", PRICE),
        // R4577000: the held Infinite Assault's set-named pools by price.
        ("infiniteassault-005", PRICE),
        ("infiniteassault-021", PRICE),
        ("infiniteassault-024", PRICE),
        // C6: IA #123's, #131's and #144's Cost hikes and caps.
        ("infiniteassault-123", PRICE),
        ("infiniteassault-131", PRICE),
        ("infiniteassault-144", PRICE),
        // R4586009: Brittle counts; #34's price.
        ("infiniteassault-006", PLAIN_DRAW),
        ("infiniteassault-020", KEYWORD),
        ("infiniteassault-028", KEYWORD),
        ("infiniteassault-030", PLAIN_DRAW),
        ("infiniteassault-081", PLAIN_DRAW),
        ("infiniteassault-218", PLAIN_DRAW),
        ("infiniteassault-034", PRICE),
        ("infiniteassault-036", KEYWORD),
        ("infiniteassault-045", KEYWORD),
        ("infiniteassault-189", KEYWORD),
        // IA #52's Brittle 1 and IA #72's "cost (0)".
        ("infiniteassault-052", KEYWORD),
        // R4588001: IA #86's Brittle 1.
        ("infiniteassault-086", KEYWORD),
        ("infiniteassault-072", PRICE),
        ("core-038", ENGINE),
        ("core-093", ENGINE),
        ("core-095", ENGINE),
        ("core-098", ENGINE),
        ("core-099", ENGINE),
        // R7203031: C #60 Pile On's Trade discount (1, Radiant 2), its script's `cost_drop_when_traded`.
        ("classic-060", ENGINE),
        ("classicplus-043", ENGINE),
        ("classicplus-062", ENGINE),
        ("classicplus-073", ENGINE),
        ("traininggrounds-039", ENGINE),
        ("meditative-039-1", ENGINE),
        ("meditative-095", ENGINE),
        ("stinkyscape-148", ENGINE),
        ("stinkyscape-150", ENGINE),
        ("stinkyscape-151", ENGINE),
        ("stinkyscape-153", ENGINE),
        ("stinkyscape-166", ENGINE),
        ("stinkyscape-167", ENGINE),
        // R3554002: S+ #78's slash lanes 2, 3 and 4, the engine's SLASH_LANES.
        ("stinkyscapeplus-078", ENGINE),
        ("core-024", FORMULA),
        ("core-031", FORMULA),
        ("core-070", FORMULA),
        // Issue #8566: Field of Dreams' "as many as it holds, plus 1".
        ("core-076", FORMULA),
        ("classicplus-053", FORMULA),
        // R5482001: C+ #54 Book of Books' "1-2", one roll of the count, and its Radiant face's Lucky 1.
        ("classicplus-054", FORMULA),
        // R3535001: S+ #87's 3X stats, a formula term (#162's Combo X gains are on a Unit, outside R1748003).
        ("stinkyscapeplus-087", FORMULA),
        ("core-082", STRUCTURE),
        ("classic-074", STRUCTURE),
        ("classicplus-019", STRUCTURE),
        ("classicplus-024", STRUCTURE),
        ("classicplus-035", STRUCTURE),
        ("classicplus-041", STRUCTURE),
        ("meditative-008", STRUCTURE),
        ("meditativeplus-020", STRUCTURE),
        ("meditativeplus-025", STRUCTURE),
        ("stinkyscape-007", STRUCTURE),
        ("stinkyscape-016", STRUCTURE),
        ("stinkyscape-046", STRUCTURE),
        ("stinkyscape-102", STRUCTURE),
        ("stinkyscape-112", STRUCTURE),
        ("stinkyscape-112-1", STRUCTURE),
        ("stinkyscape-118", STRUCTURE),
        ("stinkyscape-154", STRUCTURE),
        ("core-026", TARGETS),
        // TG #50 Legacy: Glowy Jelly Bean's Radiant "Make 2 cards", since #6510 its only number.
        ("traininggrounds-050", TARGETS),
        ("classic-029", EITHER_WAY),
        ("classic-064", EITHER_WAY),
        ("traininggrounds-034", EITHER_WAY),
        ("classicplus-t-ai-03", AI_PRINTED),
        ("classicplus-t-ai-04", AI_PRINTED),
        ("classicplus-t-ai-05", AI_PRINTED),
        ("classicplus-t-ai-06", AI_PRINTED),
        ("classicplus-t-ai-07", AI_PRINTED),
        ("classicplus-t-ai-10", AI_PRINTED),
        ("stinkyscape-t-ai-03", AI_PRINTED),
        ("stinkyscape-t-ai-05", AI_PRINTED),
        ("stinkyscape-t-ai-06", AI_PRINTED),
        // R3535001: the held Stinkyscape+ AI cards print their numbers (ST15).
        ("stinkyscapeplus-t-ai-01", AI_PRINTED),
        ("stinkyscapeplus-t-ai-02", AI_PRINTED),
        ("stinkyscapeplus-t-ai-06", AI_PRINTED),
        ("meditative-080", IMMUTABLE),
        ("stinkyscape-095", CARD_NAME),
        ("stinkyscape-159", CARD_NAME),
        ("stinkyscape-160", CARD_NAME),
        // R5235000: the held Felinors vs Humans fixed numbers: prices, keyword counts, formula terms,
        // an engine table (docs/felinors-vs-humans-set.md).
        ("felinorsvshumans-016", PRICE),
        ("felinorsvshumans-031", PRICE),
        ("felinorsvshumans-032", KEYWORD),
        ("felinorsvshumans-034", ENGINE),
        ("felinorsvshumans-049-1", KEYWORD),
        ("felinorsvshumans-050", KEYWORD),
        ("felinorsvshumans-050", PRICE),
        ("felinorsvshumans-055", KEYWORD),
        ("felinorsvshumans-061", PRICE),
        ("felinorsvshumans-066", PRICE),
        ("felinorsvshumans-087", PRICE),
        ("felinorsvshumans-091", FORMULA),
        ("felinorsvshumans-115", KEYWORD),
        ("felinorsvshumans-115", PRICE),
        ("felinorsvshumans-126", PRICE),
        ("felinorsvshumans-168", PRICE),
        ("felinorsvshumans-176", PRICE),
        ("felinorsvshumans-123", KEYWORD),
        ("felinorsvshumans-143", KEYWORD),
        ("felinorsvshumans-187", KEYWORD),
        ("felinorsvshumans-186", KEYWORD),
        ("felinorsvshumans-161", KEYWORD),
        ("felinorsvshumans-165", KEYWORD),
        // R5680000: the held Stinkyscape++ fixed numbers.
        ("stinkyscapeplusplus-012", PRICE),
        ("stinkyscapeplusplus-019", KEYWORD),
        ("stinkyscapeplusplus-022", KEYWORD),
        ("stinkyscapeplusplus-022", CARD_NAME),
        ("stinkyscapeplusplus-023", CARD_NAME),
        ("stinkyscapeplusplus-023", FORMULA),
        ("stinkyscapeplusplus-040", KEYWORD),
        ("stinkyscapeplusplus-042", CARD_NAME),
        ("stinkyscapeplusplus-042", STRUCTURE),
        ("stinkyscapeplusplus-042", PRICE),
        ("stinkyscapeplusplus-t-heavy-water", PRICE),
        // R5865100: the held Vainglorious fixed numbers.
        ("vainglorious-012", KEYWORD),
        ("vainglorious-015", KEYWORD),
        ("vainglorious-019", KEYWORD),
        ("vainglorious-021", KEYWORD),
        ("vainglorious-025", KEYWORD),
        ("vainglorious-053", KEYWORD),
        ("vainglorious-054-1", KEYWORD),
        ("vainglorious-054-2", KEYWORD),
        ("vainglorious-055", KEYWORD),
        ("vainglorious-056", KEYWORD),
        ("vainglorious-057", KEYWORD),
        ("vainglorious-058", KEYWORD),
        ("vainglorious-059", KEYWORD),
        ("vainglorious-059", PRICE),
        ("vainglorious-060", KEYWORD),
        ("vainglorious-060", PRICE),
        ("vainglorious-062", KEYWORD),
        // R7239000: the Radiant face's "twice its Unit's Attack" and "twice its Unit's Health".
        ("vainglorious-062-1", FORMULA),
        ("vainglorious-064", KEYWORD),
        ("vainglorious-065", KEYWORD),
        ("vainglorious-065", PRICE),
        ("vainglorious-065", STRUCTURE),
        ("vainglorious-070", KEYWORD),
        ("vainglorious-080-5", CARD_NAME),
        ("vainglorious-082", KEYWORD),
        ("vainglorious-082", STRUCTURE),
        // R7758000: the Vainglorious complete list's fixed numbers.
        ("vainglorious-092", KEYWORD),
        ("vainglorious-093", KEYWORD),
        ("vainglorious-097-2", KEYWORD),
        ("vainglorious-097-2", PRICE),
        ("vainglorious-097-2", STRUCTURE),
        ("vainglorious-102", PRICE),
        ("vainglorious-108", KEYWORD),
        ("vainglorious-116", KEYWORD),
        ("vainglorious-118", KEYWORD),
        ("vainglorious-119", STRUCTURE),
        ("vainglorious-128", PRICE),
        ("vainglorious-129", KEYWORD),
        ("vainglorious-130", KEYWORD),
        ("vainglorious-134", KEYWORD),
        ("vainglorious-135", KEYWORD),
        ("vainglorious-138", KEYWORD),
        ("vainglorious-139", PRICE),
        ("vainglorious-168", ENGINE),
        ("vainglorious-170", KEYWORD),
        ("vainglorious-173", PRICE),
        ("vainglorious-174", PRICE),
        ("vainglorious-187", FORMULA),
        ("vainglorious-190", EITHER_WAY),
        ("vainglorious-192", KEYWORD),
        ("vainglorious-192", PRICE),
        ("vainglorious-192", STRUCTURE),
        ("vainglorious-193", KEYWORD),
        ("vainglorious-193", PRICE),
        ("vainglorious-193", STRUCTURE),
        ("vainglorious-194", PLAIN_DRAW),
        ("vainglorious-196", KEYWORD),
        ("vainglorious-197", KEYWORD),
        ("vainglorious-199", FORMULA),
        // R7783006: #200's quest goal.
        ("vainglorious-200", QUEST_GOAL),
        ("vainglorious-206", KEYWORD),
        ("vainglorious-211", STRUCTURE),
        ("vainglorious-213", CARD_NAME),
        ("vainglorious-216", KEYWORD),
        ("vainglorious-217", STRUCTURE),
        ("vainglorious-218", PRICE),
        ("vainglorious-219", FORMULA),
        // R7239000: counts spelled as words that stay fixed. Each names what its text is built on,
        // a "twice the ..." term or a declared target count.
        ("core-065", STRUCTURE),
        ("classic-019", STRUCTURE),
        ("meditative-022-1", STRUCTURE),
        ("stinkyscapeplus-017", STRUCTURE),
        ("stinkyscapeplus-018", STRUCTURE),
        ("felinorsvshumans-100", STRUCTURE),
        ("infiniteassault-085", STRUCTURE),
        ("felinorsvshumans-150", STRUCTURE),
        ("infiniteassault-184", STRUCTURE),
        ("felinorsvshumans-131", STRUCTURE),
        ("core-040", FORMULA),
        ("stinkyscapeplus-t-warhero-token", FORMULA),
        ("infiniteassault-124", TARGETS),
        ("infiniteassault-125", TARGETS),
        ("infiniteassault-143", TARGETS),
        ("infiniteassault-157", TARGETS),
        ("stinkyscapeplus-023", TARGETS),
    ];

    fn literal(text: &str) -> String {
        let mut out = String::new();
        let mut depth = 0usize;
        for ch in text.chars() {
            match ch {
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                _ if depth == 0 => out.push(ch),
                _ => {}
            }
        }
        out
    }

    /// R7239000: a count spelled as a word (two to ten, twice, thrice) is a number the card prints, as a
    /// digit is; "a", "an", "one" and "once" are left out.
    const COUNT_WORDS: [&str; 11] =
        ["two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "twice", "thrice"];

    fn prints_a_number(text: &str) -> bool {
        let plain = literal(text);
        plain.bytes().any(|byte| byte.is_ascii_digit())
            || plain
                .split(|ch: char| !ch.is_ascii_alphabetic())
                .any(|word| COUNT_WORDS.iter().any(|count| word.eq_ignore_ascii_case(count)))
    }

    /// The cards of `cards` that print a number neither declared nor in `fixed`.
    fn unexplained_numbers<'a>(
        cards: impl IntoIterator<Item = &'a CardDef>,
        fixed: &IndexSet<&str>,
    ) -> Vec<String> {
        cards
            .into_iter()
            .filter(|card| matches!(card.type_, CardType::Spell | CardType::FieldSpell))
            .filter(|card| [&card.base.text, &card.radiant.text].iter().any(|text| prints_a_number(text)))
            .filter(|card| !fixed.contains(card.id.as_str()))
            .map(|card| format!("{} {}", card.id, card.name))
            .collect()
    }

    #[test]
    fn r7239000_a_count_spelled_as_a_word_is_a_number_a_spell_prints() {
        for text in ["Draw two cards.", "Nerf it twice.", "Two enemy Units", "three-digit"] {
            assert!(prints_a_number(text), "{text}");
        }
        for text in ["Draw {draw|card|cards}.", "Draw a card.", "Choose one:", "often", "network"] {
            assert!(!prints_a_number(text), "{text}");
        }
        jackioh_cards::register_all();
        let mut planted = card_def("core-021").clone();
        planted.id = "planted-7239".to_string();
        planted.type_ = CardType::Spell;
        planted.base.text = "Draw two cards.".to_string();
        planted.radiant.text = "Draw two cards.".to_string();
        planted.params = None;
        let fixed: IndexSet<&str> = FIXED.iter().map(|(id, _)| *id).collect();
        assert_eq!(unexplained_numbers([&planted], &fixed), vec![format!("planted-7239 {}", planted.name)]);
    }

    #[test]
    fn r1748003_every_number_a_spell_or_field_spell_prints_is_declared_or_fixed() {
        jackioh_cards::register_all();
        let fixed: IndexSet<&str> = FIXED.iter().map(|(id, _)| *id).collect();
        let mut printing: IndexSet<String> = IndexSet::new();
        for card in entries() {
            if !matches!(card.type_, CardType::Spell | CardType::FieldSpell) {
                continue;
            }
            let prints = [&card.base.text, &card.radiant.text].iter().any(|text| prints_a_number(text));
            if !prints {
                continue;
            }
            printing.insert(card.id.clone());
        }
        let unexplained = unexplained_numbers(entries(), &fixed);
        assert_eq!(unexplained, Vec::<String>::new(), "declare it as a param, or name why it is fixed");
        let stale: Vec<&str> = fixed.iter().copied().filter(|id| !printing.contains(*id)).collect();
        assert_eq!(stale, Vec::<&str>::new(), "a card here that prints no number any more");
        assert!(FIXED.iter().all(|(_, reason)| !reason.is_empty()));
        let reasons = [
            KEYWORD, PRICE, ENGINE, FORMULA, STRUCTURE, TARGETS, EITHER_WAY, AI_PRINTED, IMMUTABLE,
            CARD_NAME, QUEST_GOAL, PLAIN_DRAW,
        ];
        let distinct: IndexSet<&str> = reasons.iter().copied().collect();
        assert_eq!(distinct.len(), reasons.len());
        assert!(FIXED.iter().all(|(_, reason)| distinct.contains(reason)));
    }

    /// R3535001: the Stinkyscape+ fixed numbers are listed, each on a card of the set with its reason.
    #[test]
    fn r3535001_the_stinkyscape_plus_numbers_are_listed() {
        jackioh_cards::register_all();
        let listed: Vec<&(&str, &str)> =
            FIXED.iter().filter(|(id, _)| id.starts_with("stinkyscapeplus-")).collect();
        assert!(listed.len() > 20, "{} entries", listed.len());
        for (id, reason) in listed {
            let card = card_def(id);
            assert_eq!(card.set, SetName::StinkyscapePlus, "{id}");
            let prints = [&card.base.text, &card.radiant.text].iter().any(|text| prints_a_number(text));
            assert!(prints, "{id} prints no number: drop it from the list");
            assert!(!reason.is_empty(), "{id}");
        }
    }
}

/// R386: an ability's words (`ActivationDecl.label`) print a number its face declares through the
/// `{key}` its Activate line writes, so the button moves with the card when a patch or a tune moves it
/// (#7368, #8454, #8783).
mod r386_the_numbers_an_ability_label_prints {
    use super::*;
    use jackioh_engine::fill_text;

    const FACES: [FaceKind; 2] = [FaceKind::Base, FaceKind::Radiant];
    /// What stands between "Activate" and its colon, besides a count: "Activate Attack:", "Activate ♾️:".
    const QUALIFIERS: [&str; 2] = [" Attack", " ♾️"];

    /// A face's Activate lines, each from "Activate" on, a quoted `"Activate: …"` included.
    fn activate_lines(text: &str) -> Vec<&str> {
        text.lines()
            .flat_map(|line| line.match_indices("Activate").map(move |(at, _)| &line[at..]))
            .filter(|line| {
                let mut rest = &line["Activate".len()..];
                for qualifier in QUALIFIERS {
                    rest = rest.strip_prefix(qualifier).unwrap_or(rest);
                }
                // A count ("Activate 2:") or a price in brackets ("Activate (2 Durability):").
                rest = rest.trim_start_matches(|c: char| c == ' ' || c.is_ascii_digit());
                if rest.starts_with('(') {
                    rest = rest.split_once(')').map_or(rest, |(_, after)| after);
                }
                rest.starts_with(':')
            })
            .collect()
    }

    /// Whether `text` prints `value` as a whole number typed outside any `{…}`.
    fn types(text: &str, value: i32) -> bool {
        let mut inside = false;
        let outside: String = text
            .chars()
            .map(|c| {
                inside = (inside || c == '{') && c != '}';
                if inside { ' ' } else { c }
            })
            .collect();
        let number = value.to_string();
        outside.split(|c: char| !c.is_ascii_digit()).any(|run| run == number)
    }

    /// The declared numbers `label` types by hand: those an Activate line of the face prints through
    /// their `{key}`. One that line also prints as typed is left alone: the label's may be that fixed one.
    fn typed_by_hand(card: &CardDef, face: FaceKind, label: &str) -> Vec<String> {
        let text = match face {
            FaceKind::Base => &card.base.text,
            FaceKind::Radiant => &card.radiant.text,
        };
        let lines = activate_lines(text);
        card.params
            .iter()
            .flatten()
            .filter(|param| {
                let value = param.on(face);
                lines.iter().any(|line| writes(line, &param.key))
                    && !lines.iter().any(|line| types(line, value))
                    && !writes(label, &param.key)
                    && types(label, value)
            })
            .map(|param| param.key.clone())
            .collect()
    }

    /// Every ability label of a card's face, as its script declares it.
    fn labels(id: &str, face: FaceKind) -> Vec<String> {
        let scripts = jackioh_cards::scripts_of();
        let Some(script) = scripts.get(id) else {
            return Vec::new();
        };
        let script = match face {
            FaceKind::Base => &script.base,
            FaceKind::Radiant => &script.radiant,
        };
        script.activations.iter().map(|decl| decl.label.clone()).collect()
    }

    #[test]
    fn r386_an_ability_label_writes_no_number_its_activate_line_declares() {
        jackioh_cards::register_all();
        let mut wrong: Vec<String> = Vec::new();
        for card in entries() {
            for face in FACES {
                for label in labels(&card.id, face) {
                    for key in typed_by_hand(card, face, &label) {
                        wrong.push(format!(
                            "{} {face}: \"{label}\" types its `{key}`: write {{{key}}} as its Activate line does",
                            card.id
                        ));
                    }
                }
            }
        }
        assert_eq!(wrong, Vec::<String>::new());

        // The check itself: the four cards' labels as they were typed (#8783), face by face.
        for (id, key, base, radiant) in [
            (
                "vainglorious-025",
                "attacks",
                "A Unit of yours attacks 3 times, at random targets",
                "Give a Unit of yours First Strike this turn. It attacks 4 times, at random targets",
            ),
            (
                "vainglorious-116",
                "trapCost",
                "Discover a (2) Cost Trap and fuse it with a Scout Mine or Scout Trap",
                "Discover a Radiant (2) Cost Trap and fuse it with a Radiant Scout Mine or Scout Trap",
            ),
            (
                "vainglorious-117",
                "damage",
                "Deal 2 damage to a random enemy, once and once more for each Spell Damage you have",
                "Deal 2 damage to a random enemy, once and once more for each Spell Damage you have",
            ),
            (
                "vainglorious-172",
                "resources",
                "Activate Attack: Add 3 random Resources to your hand",
                "Activate Attack: Add 3 random Radiant Resources to your hand",
            ),
        ] {
            let card = card_def(id);
            for (face, label) in FACES.into_iter().zip([base, radiant]) {
                assert_eq!(typed_by_hand(&card, face, label), vec![key.to_string()], "{id} {face}");
            }
        }

        // Numbers fixed on purpose: a "(2)" one ability prints as typed beside another's declared 2
        // (FvH #80 Radiant), Jay Sharp-Shooter's "Pay (1)" and Viola's "last 3 Notes".
        for (id, fixed) in [
            ("felinorsvshumans-080", "(2)"),
            ("felinorsvshumans-053", "Pay (1)"),
            ("vainglorious-054", "last 3 Notes"),
        ] {
            let card = card_def(id);
            let mut seen = false;
            for face in FACES {
                for label in labels(id, face) {
                    seen |= label.contains(fixed);
                    assert_eq!(typed_by_hand(&card, face, &label), Vec::<String>::new(), "{id} {face}");
                }
            }
            assert!(seen, "{id} has no ability that says \"{fixed}\"");
        }
        // Double Counting's "Pay (1)", on its kept v0.6.9n script (R767000).
        let counting = card_def("meditative-010");
        for face in FACES {
            let label = "Pay (1) to Discover a Cry or Death card";
            assert_eq!(typed_by_hand(&counting, face, label), Vec::<String>::new(), "Double Counting {face}");
        }
    }

    #[test]
    fn r386_the_four_vainglorious_labels_read_their_declared_numbers() {
        jackioh_cards::register_all();
        // The card, its number, a face, a value moved to, and the words printed then; `None` is unmoved.
        let reads = |id: &str, key: &str, face: FaceKind, value: Option<i32>| -> String {
            let labels = labels(id, face);
            assert_eq!(labels.len(), 1, "{id} has one ability");
            let values: Option<IndexMap<String, i32>> =
                value.map(|value| [(key.to_string(), value)].into_iter().collect());
            fill_text(&labels[0], &card_def(id), face, values.as_ref())
        };
        let (base, radiant) = (FaceKind::Base, FaceKind::Radiant);

        let tornado = |face, value| reads("vainglorious-025", "attacks", face, value);
        assert_eq!(tornado(base, None), "A Unit of yours attacks 3 times, at random targets");
        assert_eq!(tornado(base, Some(5)), "A Unit of yours attacks 5 times, at random targets");
        assert_eq!(tornado(base, Some(1)), "A Unit of yours attacks 1 time, at random targets");
        assert_eq!(
            tornado(radiant, None),
            "Give a Unit of yours First Strike this turn. It attacks 4 times, at random targets"
        );
        assert_eq!(
            tornado(radiant, Some(1)),
            "Give a Unit of yours First Strike this turn. It attacks 1 time, at random targets"
        );

        let contraption = |face, value| reads("vainglorious-116", "trapCost", face, value);
        assert_eq!(
            contraption(base, None),
            "Discover a (2) Cost Trap and fuse it with a Scout Mine or Scout Trap"
        );
        assert_eq!(
            contraption(base, Some(3)),
            "Discover a (3) Cost Trap and fuse it with a Scout Mine or Scout Trap"
        );
        assert_eq!(
            contraption(radiant, None),
            "Discover a Radiant (2) Cost Trap and fuse it with a Radiant Scout Mine or Scout Trap"
        );
        assert_eq!(
            contraption(radiant, Some(3)),
            "Discover a Radiant (3) Cost Trap and fuse it with a Radiant Scout Mine or Scout Trap"
        );

        for face in FACES {
            let aftershock = |value| reads("vainglorious-117", "damage", face, value);
            let words = |damage: i32| {
                format!(
                    "Deal {damage} damage to a random enemy, once and once more for each Spell Damage you have"
                )
            };
            assert_eq!(aftershock(None), words(2));
            assert_eq!(aftershock(Some(7)), words(7));
        }

        let miner = |face, value| reads("vainglorious-172", "resources", face, value);
        assert_eq!(miner(base, None), "Activate Attack: Add 3 random Resources to your hand");
        assert_eq!(miner(base, Some(6)), "Activate Attack: Add 6 random Resources to your hand");
        assert_eq!(miner(base, Some(1)), "Activate Attack: Add 1 random Resource to your hand");
        assert_eq!(miner(radiant, None), "Activate Attack: Add 3 random Radiant Resources to your hand");
        assert_eq!(miner(radiant, Some(1)), "Activate Attack: Add 1 random Radiant Resource to your hand");
    }
}
