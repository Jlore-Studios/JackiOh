//! B3.4 rule 5, R277, R482: numbers Degrade/Upgrade move are declared as `params` (docs/classic-sets.md
//! B6–B7, B8). `fill_params` turns `{key}` into player-facing text.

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

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// The words a count may carry between its number and its noun ("1 random cards", "1 Rare Weapons",
/// "1 most expensive permanents"): a named list only, never a generic "ends in s" rule, so a singular
/// name ending in "s" (Stratos, Super-Virus) cannot match.
/// Note: `most expensive` is one entry with its space: a modifier strip requires a space after it.
const COUNT_MODIFIERS: &[&str] = &[
    "random",
    "other",
    "Radiant",
    "Rare",
    "Epic",
    "Legendary",
    "Common",
    "CN",
    "Metal",
    "most expensive",
];

/// `\b<number> <noun>\b` for a number `accept` takes and a noun of `nouns`: a run of digits that starts at a
/// word boundary, one space, any of `COUNT_MODIFIERS` each followed by a space, the noun, and a word
/// boundary after it (the hand-written form of the two regular expressions R482's last check uses; there
/// is no regex crate). A number after a slash is a stat pair's
/// health ("random 1/1 Units", M #51 Devin Bot's since issue #5347 declared its Overload), never a count.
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
        &[
            "card",
            "time",
            "Plague Counter",
            "Unit",
            "Spell",
            "Weapon",
            "Crawler",
            "Scrap",
            "permanent",
        ],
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
        assert_eq!(
            filled_with(&flame, FaceKind::Base, "damage", 5),
            "Trample\nDeal 5 damage."
        );
        let none: IndexMap<String, i32> = IndexMap::new();
        assert_eq!(
            fill_params(&flame, FaceKind::Radiant, Some(&none)),
            "Trample\nDeal 8 damage."
        );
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
                .flat_map(|text| {
                    param_placeholders(text)
                        .into_iter()
                        .map(|placeholder| placeholder.key)
                })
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
        // A Radiant-only number: Bread and Butter's multiplier ("X = 3 × the Float") exists on its Radiant
        // face only, so it is tuned there alone (R824000). (Cloaked Toe Cracker's "gain 1 mana" was the
        // example until issue #4440 took it.)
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
        // A base-only number: Cloaked Toe Cracker's discount since issue #4440, its Radiant face's Traps
        // costing (0).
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
            card_def(id)
                .params
                .unwrap_or_default()
                .into_iter()
                .map(|param| param.key)
                .collect()
        };
        assert_eq!(
            serde_json::to_value(&card_def("classicplus-038").base.keywords).expect("keywords serialize"),
            json!([{ "kind": "Spell Damage", "n": 2 }])
        );
        assert_eq!(keys("classicplus-038"), Vec::<String>::new());
        assert_eq!(keys("classicplus-019-1"), Vec::<String>::new());
        assert_eq!(
            keys("classicplus-074"),
            vec!["plays".to_string(), "brittleGain".to_string()]
        );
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
        // An Activate's use count is its label, `Activate:` or `Activate N:`, which Upgrade and Degrade move
        // through the "Activate" tuning key: a `{param}` there would be a number a Buff moves while the uses
        // stay, so no face prints one (Stinkyscape+ #8–#11, #35, #38 and #109 among others, #3596).
        for card in entries() {
            for face in [&card.base, &card.radiant] {
                for line in face.text.lines() {
                    // `Activate: {key}:` or `Activate {key}:`: a param standing as the label. A param in the
                    // effect after the label (Meditative #97.2's "Activate: {chance}% chance…") is the
                    // effect's own number.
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
        // Pickle: "they discard {discard|random card|random cards}" (#911 says the discard is random).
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
        // Meditative+ #1.1 Base Camp and #1.2 Spa Day, the AI cards the Meditative+ brief defines for Bob's
        // Plan, tune their numbers as their §8.9 rows say (R1185000).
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
/// only one face prints is tuned on that face alone (R749, R1431, R824000), and a number that belongs to a
/// power is tuned only while the card has that power (R1430).
mod r1430_r1431_the_numbers_a_change_reaches {
    use super::*;
    use jackioh_engine::effects::TuneDirection;
    use jackioh_engine::testkit::{numbers_on, param_value, step_param, steppable_params};
    use jackioh_engine::{ParamTunedOn, PlayerId};

    fn writes(text: &str, key: &str) -> bool {
        param_placeholders(text)
            .iter()
            .any(|placeholder| placeholder.key == key)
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
                assert!(
                    !numbers_on(s.state(), s.card(shining.as_str()))
                        .iter()
                        .any(|entry| entry.id == id)
                );
                assert!(
                    numbers_on(s.state(), s.card(plain.as_str()))
                        .iter()
                        .any(|entry| entry.id == id)
                );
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
        // The thirteen numbers issue #556 marked and issue #1748's two (#21's discards and #42's chance,
        // R1748003), C #37's `flashback`, the base face's alone since issue #4440 (R4154202), and the
        // Meditative set's own, which §8.8 tunes "on the base face only": M #14's draws, M #37's surcharge
        // (R1748003), M #49.1's picks (#529) and M #76's marks (and M #10's price from issue #4154,
        // R4154211, until issue #4440 took it away), and M #6's bonus since issue #5347 (R5347005). The held sets join batch by batch (Meditative+, R1178000; Stinkyscape, R1857000;
        // Training Grounds, R2194000, its snapshots' among them, R2195003): each number is held to the rule
        // above; the pinned lists are the shipped.
        base_only.retain(|entry| {
            !entry.starts_with("meditativeplus-")
                && !entry.starts_with("stinkyscape-")
                && !entry.starts_with("traininggrounds-")
                && !entry.starts_with("stinkyscapeplus-")
                && !entry.starts_with("felinorsvshumans-")
        });
        let (meditative, shipped): (Vec<String>, Vec<String>) = base_only
            .into_iter()
            .partition(|entry| entry.starts_with("meditative-"));
        // #2657's Bear Honeypot `tokens`, the base face's "Summon 2" (its Radiant face fills the board),
        // #3140's C+ #16 Conjure Rush Token+ `tails`, the base face's coin flip, "2 on tails", and C #6's
        // `discount`, the base face's "(2) less" since issue #4440 (its Radiant face's Traps cost (0)).
        assert_eq!(shipped.len(), 19, "{shipped:#?}");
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
                assert!(
                    !numbers_on(s.state(), s.card(plain.as_str()))
                        .iter()
                        .any(|entry| entry.id == id)
                );
                assert!(
                    numbers_on(s.state(), s.card(shining.as_str()))
                        .iter()
                        .any(|entry| entry.id == id)
                );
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
        // Core, Classic and Classic+: the thirty-one numbers issue #824 marked and the thirteen before
        // (C #46's and C #54's among them, R749), less C #59's tokens and C #75's draw, which both faces
        // print (#2020), and C+ #68's `setCost`, which both faces print since issue #3951, and C #37's
        // `flashback`, the Radiant face's alone from issue #4154 (R4154201) until issue #4440 made it the
        // base face's; and the Meditative set's
        // nineteen (twenty until issue #4154 took M #1's Cry and its `mana` away, R4154207; twenty-three
        // until #3140 made M #81's draw both faces', twenty-two until issue #3951 made M #19.1's `mana`
        // both faces', twenty-one until issue #3996 took M #78's `discount` away), less M #1's draw (both
        // faces), with M #37's and M #38's `setCost` (R1748003).
        let meditative = radiant_only
            .iter()
            .filter(|entry| entry.starts_with("meditative-"))
            .count();
        // The held sets (Meditative+, R1178000; Stinkyscape, R1857000; Training Grounds, R2194000; the
        // single-player Infinite Assault, R4577000) join the count batch by batch: each number is held to
        // the rule above; the pinned counts are the shipped.
        let held = radiant_only
            .iter()
            .filter(|entry| {
                entry.starts_with("meditativeplus-")
                    || entry.starts_with("stinkyscape-")
                    || entry.starts_with("traininggrounds-")
                    || entry.starts_with("stinkyscapeplus-")
                    || entry.starts_with("infiniteassault-")
                    || entry.starts_with("felinorsvshumans-")
            })
            .count();
        // #2657's Anti-oneshot Armor `armor`, its Radiant face's "Your hero has Armor 1", and less
        // M #49.1's `radiants`, gone with its start-of-turn text, and C #6's `mana`, gone with its Radiant
        // face's gain since issue #4440; M #48's `refresh` joins the Meditative set's, its Radiant face's
        // "Replenish 2 mana" since issue #4665 (R4665007).
        assert_eq!(
            (radiant_only.len() - meditative - held, meditative),
            (41, 20),
            "{radiant_only:#?}"
        );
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
                let script = scripts
                    .get(&card.id)
                    .unwrap_or_else(|| panic!("{} has a script", card.id));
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
        // Only #98 Heroic Power's numbers belong to a power, all eleven of them (R3551002).
        assert_eq!(owned.len(), 11, "{owned:#?}");
        assert!(
            owned.iter().all(|entry| entry.starts_with("core-098 ")),
            "{owned:#?}"
        );
    }
}

/// R1748003 (issue #1748): every number a Spell or a Field Spell prints is a declared number, written
/// `{key}`, or is fixed for one of the reasons below, each card's reason named here.
mod r1748003_the_numbers_a_spell_or_field_spell_prints {
    use super::*;
    use jackioh_engine::CardType;

    /// A numbered keyword's count (Lucky, Spell Damage, Echo, …), which the X row tunes (R482).
    const KEYWORD: &str = "a numbered keyword's count, which the X row tunes";
    /// A price: a cost a filter or a threshold names, an Embiggened or other dearer play's price, or a
    /// cap on a cost, which the cost row and R65 own.
    const PRICE: &str = "a price a filter, a threshold, a dearer play or a cap names";
    const ENGINE: &str = "a table the engine holds, not one number the card declares";
    const FORMULA: &str = "a term of a formula, which no step moves as one number";
    const STRUCTURE: &str = "what the card's text is built on, not an amount";
    const TARGETS: &str = "how many cards the play declares";
    /// A number whose better way hangs on the target, so neither a Buff nor a Nerf has a way to move it:
    /// a hero's health set to 13, Malzahar's Recycler's discard that draws as many, CN Peptides' 50%
    /// (Buffs on your Unit, a destroy on an enemy's, R902).
    const EITHER_WAY: &str = "a number whose better way hangs on the target";
    /// An AI generated card's printed number: B8 gives them no Numbers line (R482).
    const AI_PRINTED: &str = "an AI generated card's printed number (R482)";
    /// An Immutable card's number: neither a Buff nor a Nerf reaches it (R386).
    const IMMUTABLE: &str = "an Immutable card's number, which nothing tunes";
    const CARD_NAME: &str = "a digit in a card name the text names";

    const FIXED: &[(&str, &str)] = &[
        ("core-023", KEYWORD),
        // R5236006: Core #79 Twinspell's base face prints Durability 1 since issue #5236.
        ("core-079", KEYWORD),
        // R5347003: S+ #61.1 Shawarma Law's Brittle 4, both faces' since issue #5347.
        ("stinkyscapeplus-061-1", KEYWORD),
        // R2195003: the snapshot of Core #23, TG #49 (TG #50's numbers are declared since issue #4665).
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
        ("stinkyscape-t-korrelite", KEYWORD),
        ("stinkyscape-t-axnit", KEYWORD),
        ("traininggrounds-010", KEYWORD),
        // R3535001: the held Stinkyscape+ set's numbered-keyword counts (S+ #6.1's Woozy,
        // #20's Lucky, #55's Armor) and #6.2's Temporary 2 (R3566004).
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
        // Issue #4154: S #18's and M #7's Tribute 1, a count R3535001 lists the same way for the
        // Stinkyscape+ set's Tributes.
        ("stinkyscape-018", PRICE),
        ("meditative-007", PRICE),
        // R3535001: the held Stinkyscape+ set's costs, thresholds and launch prices, which no
        // Buff or Nerf moves (S+ #24's and #138's and #139's embiggen lines; #39's, #52's, #53's,
        // #57's, #59's, #68's, #69.1's, #75.1's, #82's, #97's, #98's, #103's, #104's, #128's,
        // #129's Tribute counts, #142's, #155's and #166's; #130 and #131 print no Tribute since issue #5382).
        ("stinkyscapeplus-024", PRICE),
        ("stinkyscapeplus-039", PRICE),
        ("stinkyscapeplus-052", PRICE),
        ("stinkyscapeplus-053", PRICE),
        ("stinkyscapeplus-057", PRICE),
        ("stinkyscapeplus-059", PRICE),
        ("stinkyscapeplus-068", PRICE),
        ("stinkyscapeplus-069-1", PRICE),
        ("stinkyscapeplus-075-1", PRICE),
        ("stinkyscapeplus-082", PRICE),
        // R4353023: S+ #96's Embiggened price and the (1) less and (0) it gives the cards it adds.
        ("stinkyscapeplus-096", PRICE),
        ("stinkyscapeplus-097", PRICE),
        ("stinkyscapeplus-098", PRICE),
        ("stinkyscapeplus-103", PRICE),
        ("stinkyscapeplus-104", PRICE),
        // R4589000: the held Infinite Assault set's numbered-keyword counts (IA #98's Echo,
        // #104's Echo) and #103's tax (a price, R65).
        ("infiniteassault-098", KEYWORD),
        ("infiniteassault-104", KEYWORD),
        ("infiniteassault-103", PRICE),
        ("stinkyscapeplus-128", PRICE),
        ("stinkyscapeplus-129", PRICE),
        ("stinkyscapeplus-138", PRICE),
        ("stinkyscapeplus-139", PRICE),
        ("stinkyscapeplus-142", PRICE),
        ("stinkyscapeplus-155", PRICE),
        ("stinkyscapeplus-166", PRICE),
        // R4577000: the held Infinite Assault's set-named pools by price, IA #5's (1) Cost Units,
        // #21's (2) Cost or less and #24's Costs from (1) to (3).
        ("infiniteassault-005", PRICE),
        ("infiniteassault-021", PRICE),
        ("infiniteassault-024", PRICE),
        // C6 (#4590): IA #123's hike, #131's and #144's Cost caps and #144's hike.
        ("infiniteassault-123", PRICE),
        ("infiniteassault-131", PRICE),
        ("infiniteassault-144", PRICE),
        // R4586009: Brittle counts; #34's price.
        ("infiniteassault-028", KEYWORD),
        ("infiniteassault-034", PRICE),
        ("infiniteassault-036", KEYWORD),
        ("infiniteassault-045", KEYWORD),
        ("infiniteassault-189", KEYWORD),
        // IA #52's Brittle 1 and IA #72's "cost (0)" (issue #4587).
        ("infiniteassault-052", KEYWORD),
        // R4588001: IA #86's Brittle 1.
        ("infiniteassault-086", KEYWORD),
        ("infiniteassault-072", PRICE),
        ("core-038", ENGINE),
        ("core-093", ENGINE),
        ("core-095", ENGINE),
        ("core-098", ENGINE),
        ("core-099", ENGINE),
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
        ("classicplus-053", FORMULA),
        // R5482001: C+ #54 Book of Books' "1-2", one roll of the count, and its Radiant face's Lucky 1.
        ("classicplus-054", FORMULA),
        // R3535001: S+ #87's 3X stats, a term of a formula (#162's Combo X gains are on a
        // Unit, which R1748003 does not hold to this).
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
        // R3535001: the held Stinkyscape+ set's AI cards print their numbers (ST15).
        ("stinkyscapeplus-t-ai-01", AI_PRINTED),
        ("stinkyscapeplus-t-ai-02", AI_PRINTED),
        ("stinkyscapeplus-t-ai-06", AI_PRINTED),
        ("meditative-080", IMMUTABLE),
        ("stinkyscape-095", CARD_NAME),
        ("stinkyscape-159", CARD_NAME),
        ("stinkyscape-160", CARD_NAME),
        // R5235000: the held Felinors vs Humans set's fixed numbers (issue #5235): prices, numbered-keyword
        // counts, formula terms and an engine table its stage A entries print (docs/felinors-vs-humans-set.md).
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

    #[test]
    fn r1748003_every_number_a_spell_or_field_spell_prints_is_declared_or_fixed() {
        jackioh_cards::register_all();
        let fixed: IndexSet<&str> = FIXED.iter().map(|(id, _)| *id).collect();
        let mut printing: IndexSet<String> = IndexSet::new();
        let mut unexplained: Vec<String> = Vec::new();
        for card in entries() {
            if !matches!(card.type_, CardType::Spell | CardType::FieldSpell) {
                continue;
            }
            let prints = [&card.base.text, &card.radiant.text]
                .iter()
                .any(|text| literal(text).bytes().any(|byte| byte.is_ascii_digit()));
            if !prints {
                continue;
            }
            printing.insert(card.id.clone());
            if !fixed.contains(card.id.as_str()) {
                unexplained.push(format!("{} {}", card.id, card.name));
            }
        }
        assert_eq!(
            unexplained,
            Vec::<String>::new(),
            "declare it as a param, or name why it is fixed"
        );
        let stale: Vec<&str> = fixed
            .iter()
            .copied()
            .filter(|id| !printing.contains(*id))
            .collect();
        assert_eq!(
            stale,
            Vec::<&str>::new(),
            "a card here that prints no number any more"
        );
        assert!(FIXED.iter().all(|(_, reason)| !reason.is_empty()));
        let reasons = [
            KEYWORD, PRICE, ENGINE, FORMULA, STRUCTURE, TARGETS, EITHER_WAY, AI_PRINTED, IMMUTABLE, CARD_NAME,
        ];
        let distinct: IndexSet<&str> = reasons.iter().copied().collect();
        assert_eq!(distinct.len(), reasons.len());
        assert!(FIXED.iter().all(|(_, reason)| distinct.contains(reason)));
    }

    /// R3535001: the Stinkyscape+ set's fixed numbers are listed, each on a card of the set that prints
    /// one, with the reason its number is no param.
    #[test]
    fn r3535001_the_stinkyscape_plus_numbers_are_listed() {
        jackioh_cards::register_all();
        let listed: Vec<&(&str, &str)> = FIXED
            .iter()
            .filter(|(id, _)| id.starts_with("stinkyscapeplus-"))
            .collect();
        assert!(listed.len() > 20, "{} entries", listed.len());
        for (id, reason) in listed {
            let card = card_def(id);
            assert_eq!(card.set, SetName::StinkyscapePlus, "{id}");
            let prints = [&card.base.text, &card.radiant.text]
                .iter()
                .any(|text| literal(text).bytes().any(|byte| byte.is_ascii_digit()));
            assert!(prints, "{id} prints no number: drop it from the list");
            assert!(!reason.is_empty(), "{id}");
        }
    }
}
