//! R10100000: every sentence the engine or a card's script puts in front of a player has words, read off what
//! the cards do rather than off their sources. The sweep plays each card on both faces and takes every string of
//! both seats' views; the walk takes what a script declares, which play seldom reaches. Both ask the reader's own
//! lookup (`Words::said`) in Chinese, whose table every other language that is on must match
//! (`crates/scans/tests/acceptance.rs`, which also reads the literals no game gets to).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use jackioh_cards::KEPT_SCRIPTS;
use jackioh_cards::ky_last_exam_bank::KY_LAST_EXAM_BANK;
use jackioh_cards::ky_test_bank::{KY_TEST_BANK, KY_TEST_BANK_V0_5_2};
use jackioh_engine::catalog::{code_block_of, past_card_of, past_ids_of, registered_catalog};
use jackioh_engine::config::{FIELD_CRAFT_COSTS, UNIT_ZONES};
use jackioh_engine::script::{CardScripts, Script};
use jackioh_engine::scripts::scripts_ref;
use jackioh_engine::subsystems::field_craft::{compile_field_scripts, field_recipe, field_words};
use jackioh_engine::subsystems::hero_power::{PowerEdition, power_abilities};
use jackioh_engine::testkit::scenario;
use jackioh_engine::wire::{
    Action, ActionBody, CardDef, CardType, CraftFieldOption, FaceKind, PlayerId, PromptKind, fill_text,
};
use jackioh_engine::{GameState, legal_actions, reduce, view_for};
use jackioh_shared::face::{Language, Locale, Words};
use serde_json::{Value, json};

fn ready() {
    jackioh_cards::register_all();
}

/// The fields of a view that hold no words: ids, codes and glyphs, each by the end of its path. Any other field's
/// strings are owed words, so a new one is owed them unless it is named here.
const CODES: &[&str] = &[
    ".ability",
    ".active",
    ".adjective",
    ".attackerId",
    ".auraChain",
    ".better",
    ".change.key",
    ".change.kind",
    ".choice",
    ".choiceId",
    ".color",
    ".craftMode",
    ".createdBy",
    ".defId",
    ".element",
    ".enchantments.from",
    ".enchantments.group",
    ".enchantments.kind",
    ".events.anomaly",
    ".events.byInstanceId",
    ".events.counter",
    ".events.direction",
    ".events.emote",
    ".events.for",
    ".events.fromDefId",
    ".events.guess",
    ".events.how",
    ".events.key",
    ".events.killerId",
    ".events.kind",
    ".events.outcome",
    ".events.pieces",
    ".events.quest",
    ".events.reason",
    ".events.resource",
    ".events.reward",
    ".events.to",
    ".events.type",
    ".events.what",
    ".events.wonBy",
    ".events.zone",
    ".formerId",
    ".frame",
    ".gradeLetter",
    ".hat",
    ".hats",
    ".heroic.options",
    ".hook",
    ".id",
    ".instanceId",
    ".instanceIds",
    ".maker",
    ".mark",
    ".modifierId",
    ".newInstanceId",
    ".nodes.reward",
    ".noun",
    ".offers.shop",
    ".opponent",
    ".option",
    ".options.key",
    ".pending.kind",
    ".pending.money",
    ".phase",
    ".pieceId",
    ".player",
    ".power.name",
    ".powers.name",
    ".result.reason",
    ".resultInstanceId",
    ".revealAt",
    ".secretId",
    ".sourceDefId",
    ".sourceId",
    ".stages.state",
    ".targetId",
    ".targets",
    ".toDefId",
    ".verb",
    ".verbs",
    ".zone.z",
];

/// The fields that hold a card's own words, which R1303 and R9599000 hold: its definition, and the labels its
/// preview finds in its text.
const CARD_WORDS: &[&str] = &[".defs", ".face", ".preview.label"];

fn is_among(paths: &[&str], path: &str) -> bool {
    paths.iter().any(|end| path.ends_with(end))
}

/// The strings of `value` a player may read, each with the field that holds it.
fn strings(value: &Value, path: &str, out: &mut BTreeMap<String, String>) {
    if is_among(CARD_WORDS, path) {
        return;
    }
    match value {
        Value::String(text) if !is_among(CODES, path) => {
            out.entry(text.clone()).or_insert_with(|| path.to_string());
        }
        Value::Array(items) => items.iter().for_each(|item| strings(item, path, out)),
        Value::Object(fields) => {
            fields.iter().for_each(|(name, item)| strings(item, &format!("{path}.{name}"), out))
        }
        _ => {}
    }
}

/// R10803000: the Choose one options each card's scripts declare, today's and the kept ones.
fn declared_options() -> &'static BTreeMap<String, BTreeSet<String>> {
    static OPTIONS: OnceLock<BTreeMap<String, BTreeSet<String>>> = OnceLock::new();
    OPTIONS.get_or_init(|| {
        let mut options: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let kept = KEPT_SCRIPTS.iter().map(|(id, _, script)| ((*id).to_string(), script()));
        for (id, scripts) in jackioh_cards::scripts_of().into_iter().chain(kept) {
            let of_card = options.entry(id).or_default();
            for script in [&scripts.base, &scripts.radiant] {
                let activated = script.activations.iter().flat_map(|activation| &activation.modes);
                for decl in script.modes.iter().chain(activated) {
                    if decl.kind == PromptKind::Mode {
                        of_card.extend(decl.options.iter().cloned());
                    }
                }
            }
        }
        options
    })
}

/// R10803000: drops the label of each option that is its own key and that the asking card declares: the client
/// shows that card's words for it (`modeText.test.ts` holds them), never the label.
fn drop_declared_keys(view: &mut Value) {
    let pending = &mut view["pending"];
    let Some(declared) =
        pending["sourceDefId"].as_str().and_then(|id| declared_options().get(past_card_of(id)))
    else {
        return;
    };
    for option in pending["options"].as_array_mut().into_iter().flatten() {
        let key = option["key"].as_str().and_then(|key| key.strip_prefix("mode:"));
        if key.is_some_and(|key| option["label"] == key && declared.contains(key)) {
            option.as_object_mut().expect("an option").remove("label");
        }
    }
}

/// The words of a formula: "lim", "det".
const FUNCTIONS: &[&str] = &[
    "arctan", "cos", "cosh", "coth", "det", "dx", "dt", "erf", "exp", "gcd", "lim", "ln", "log", "max",
    "min", "mod", "sec", "sgn", "sin", "sinh", "tan", "tanh", "tr",
];

/// Whether `text` has no word of a language: single letters, initials, symbols ("2πi") and the names of functions.
fn is_a_formula(text: &str) -> bool {
    text.split(|c: char| !c.is_alphabetic()).all(|run| {
        run.chars().count() < 2
            || run.chars().all(char::is_uppercase)
            || !run.is_ascii()
            || FUNCTIONS.contains(&run)
    })
}

/// `text` as the client fills it (`{attacks|time|times}`), once for one of what it counts and once for more.
fn filled(text: &str) -> Vec<String> {
    let Some((before, rest)) = text.split_once('{') else {
        return vec![text.to_string()];
    };
    let Some((token, after)) = rest.split_once('}') else {
        return vec![text.to_string()];
    };
    let parts: Vec<&str> = token.split('|').collect();
    // A set in an exam question ("{0, …, 6}") is no token.
    if !parts[0].chars().all(|c| c.is_ascii_alphabetic()) {
        return filled(after).into_iter().map(|after| format!("{before}{{{token}}}{after}")).collect();
    }
    let values = match parts[..] {
        [_, one, many] => vec![format!("1 {one}"), format!("2 {many}")],
        _ => vec!["2".to_string()],
    };
    let after = filled(after);
    values.iter().flat_map(|value| after.iter().map(move |after| format!("{before}{value}{after}"))).collect()
}

/// Fails with each of `sentences` that has no words in Chinese, beside where it was read.
fn assert_said(sentences: &BTreeMap<String, String>) {
    let words = Words::new(Locale::ZhCn);
    let missing: Vec<String> = sentences
        .iter()
        // Guess the card shows a card's own code.
        .filter(|(text, _)| {
            !is_a_formula(text) && !registered_catalog().keys().any(|id| code_block_of(id) == Some(text))
        })
        .flat_map(|(text, at)| filled(text).into_iter().map(move |text| (text, at)))
        .filter(|(text, _)| words.said(text).is_none())
        .map(|(text, at)| format!("{text:?} ({at})"))
        .collect();
    assert!(
        missing.is_empty(),
        "{} sentences a player reads have no words (docs/ADDING_CARDS.md, row 11):\n{}",
        missing.len(),
        missing.join("\n")
    );
}

// ---- the sweep

const PARTS: usize = 4;

/// How many actions each card's game takes.
const STEPS: usize = 9;

/// What one part of the sweep has to see at the least, so that an empty one cannot pass.
const FEWEST_SENTENCES: usize = 500;

/// Which of the legal actions is taken first: an answer, then the card, its ability and its attack.
fn rank(action: &ActionBody) -> usize {
    match action {
        ActionBody::Activate { .. } => 1,
        ActionBody::Play { .. } => 2,
        ActionBody::Attack { .. } => 3,
        ActionBody::EndTurn => 5,
        ActionBody::Concede | ActionBody::OfferDraw => 9,
        _ => 0,
    }
}

fn play(id: &str, def: &CardDef, radiant: bool, out: &mut BTreeMap<String, String>) {
    let card = json!({ "def": id, "radiant": radiant });
    let stands = !matches!(def.type_, CardType::Spell);
    // Its friend stands in the last lane, clear of a wide card.
    let friend = json!({ "def": "core-020", "lane": UNIT_ZONES });
    let field = if stands { json!([card, friend]) } else { json!([friend]) };
    let mut s = scenario(json!({
        "seed": format!("sentences-{id}-{radiant}"),
        "p1": {
            "hand": [card, "core-011"],
            "field": field,
            "mana": 10,
            "library": ["core-011", "core-020", "core-010", "core-011", "core-020"],
        },
        "p2": { "hand": ["core-011", "core-020"], "field": ["core-020"], "library": ["core-011", "core-020"] },
    }));
    let mut state: GameState = s.state_mut().clone();
    for step in 0..STEPS {
        for seat in [PlayerId::P1, PlayerId::P2] {
            let mut view = serde_json::to_value(view_for(&state, seat)).expect("a view");
            drop_declared_keys(&mut view);
            strings(&view, "", out);
        }
        let seat = state.pending.as_ref().map_or(state.active, |pending| pending.player_id);
        let actions = legal_actions(&state, seat);
        let Some(first) = actions.iter().map(rank).min() else {
            break;
        };
        let choices: Vec<&ActionBody> = actions.iter().filter(|action| rank(action) == first).collect();
        let action = Action::new(choices[step % choices.len()].clone(), seat, format!("s{step}"));
        let result = reduce(&state, &action);
        assert!(result.error.is_none(), "{id}: a legal action was refused: {:?}", result.error);
        state = result.state;
    }
}

fn sweep(part: usize) {
    ready();
    let mut seen = BTreeMap::new();
    for (id, def) in registered_catalog().iter().skip(part).step_by(PARTS) {
        for radiant in [false, true] {
            play(id, def, radiant, &mut seen);
        }
    }
    let sentences = seen.keys().filter(|text| text.contains(' ')).count();
    assert!(sentences >= FEWEST_SENTENCES, "only {sentences} sentences seen");
    assert_said(&seen);
}

#[test]
fn r10100000_every_sentence_a_card_shows_in_play_has_words_a() {
    sweep(0);
}

#[test]
fn r10100000_every_sentence_a_card_shows_in_play_has_words_b() {
    sweep(1);
}

#[test]
fn r10100000_every_sentence_a_card_shows_in_play_has_words_c() {
    sweep(2);
}

#[test]
fn r10100000_every_sentence_a_card_shows_in_play_has_words_d() {
    sweep(3);
}

#[test]
fn r10803000_only_a_declared_mode_key_is_exempt() {
    ready();
    let read = |source: Value, key: &str, label: &str| {
        let mut view = json!({
            "pending": { "sourceDefId": source, "options": [{ "key": key, "label": label }] },
        });
        drop_declared_keys(&mut view);
        let mut out = BTreeMap::new();
        strings(&view, "", &mut out);
        out.into_keys().collect::<Vec<String>>()
    };
    // Profe Yates's kept script declares it, today's does not.
    let yates = || json!("stinkyscapeplus-004");
    assert!(read(yates(), "mode:ironMandate", "ironMandate").is_empty());
    assert!(read(json!("stinkyscapeplus-004@v0.6.6h"), "mode:ironMandate", "ironMandate").is_empty());
    assert!(read(json!("core-087"), "mode:health", "health").is_empty(), "a script of today");
    // What the client draws as the engine wrote it still owes words.
    for (source, key, label) in [
        (yates(), "mode:noSuchOption", "noSuchOption"),
        (yates(), "mode:ironMandate", "Iron Mandate (2)"),
        (yates(), "ironMandate", "ironMandate"),
        (json!("core-087"), "mode:ironMandate", "ironMandate"),
        (Value::Null, "mode:ironMandate", "ironMandate"),
    ] {
        assert_eq!(read(source, key, label), [label], "{key} {label}");
    }
    let mut elsewhere = json!({ "pending": { "sourceDefId": yates(), "prompt": "ironMandate" } });
    drop_declared_keys(&mut elsewhere);
    assert_eq!(elsewhere["pending"]["prompt"], "ironMandate");
}

// ---- what a script declares

type Take<'a> = dyn FnMut(&str, &str) + 'a;

fn declared_by(at: &str, script: &Script, take: &mut Take<'_>) {
    for ability in &script.activations {
        take(at, &ability.label);
    }
    for quest in script.quests.iter().flat_map(|book| &book.quests) {
        take(at, &quest.text);
    }
    for reward in script.quests.iter().flat_map(|book| &book.rewards) {
        take(at, &reward.text);
    }
    for stage in &script.stages {
        take(at, &stage.name);
        take(at, &stage.reward.text);
        stage.goals.iter().for_each(|goal| take(at, &goal.text));
    }
}

fn declared(at: &str, scripts: &CardScripts, take: &mut Take<'_>) {
    declared_by(at, &scripts.base, take);
    declared_by(at, &scripts.radiant, take);
}

#[test]
fn r10100000_every_sentence_a_card_declares_has_words() {
    ready();
    let mut found: BTreeMap<String, String> = BTreeMap::new();
    let mut take = |at: &str, text: &str| {
        found.entry(text.to_string()).or_insert_with(|| at.to_string());
    };
    let state = scenario(json!({})).state().clone();
    for (id, def) in registered_catalog() {
        declared(id, &scripts_ref(&state, id), &mut take);
        for past in past_ids_of(id) {
            declared(&past, &scripts_ref(&state, &past), &mut take);
        }
        // What it grants another card, and the name of each of its numbers.
        for (face, kind) in [(&def.base, FaceKind::Base), (&def.radiant, FaceKind::Radiant)] {
            for text in face.grants.iter().flat_map(|grants| grants.values()) {
                take(id, &fill_text(text, def, kind, None));
                take(id, text);
            }
        }
        for param in def.params.iter().flatten() {
            take(id, &format!("{} (2)", param.key));
        }
    }
    for edition in [PowerEdition::Thirteen, PowerEdition::EndTimes] {
        for radiant in [false, true] {
            for ability in power_abilities(radiant, edition) {
                take("Heroic Power", &ability.label);
            }
        }
    }
    for cost in FIELD_CRAFT_COSTS {
        for first in CraftFieldOption::ALL {
            take("a crafted Field Spell", first.as_str());
            take("a crafted Field Spell", &field_words(*first, cost).expect("its words"));
            for second in CraftFieldOption::ALL.iter().filter(|second| *second != first) {
                let recipe = field_recipe(cost, [*first, *second]).expect("a recipe");
                let scripts = compile_field_scripts(&recipe, &[*first, *second]);
                declared("a crafted Field Spell", &scripts, &mut take);
            }
        }
    }
    for problem in KY_TEST_BANK.iter().chain(KY_TEST_BANK_V0_5_2.iter()) {
        take(&problem.id, &problem.statement);
        problem.options.iter().for_each(|option| take(&problem.id, option));
    }
    for problem in KY_LAST_EXAM_BANK {
        take(problem.id, problem.statement);
        problem.options.iter().for_each(|option| take(problem.id, option));
    }
    // The words a Call to Chaos's reel and the log show in place of its clause.
    let names: Value =
        serde_json::from_str(include_str!("../data/chaos-names.json")).expect("chaos-names.json");
    for name in names.as_object().expect("editions").values() {
        for (clause, name) in name.as_object().expect("an edition") {
            take("chaos-names.json", clause);
            take("chaos-names.json", name.as_str().expect("a name"));
        }
    }
    assert!(found.len() >= FEWEST_SENTENCES, "only {} sentences declared", found.len());
    assert_said(&found);
}

// ---- a sentence put together from known parts

/// The language files as they ship.
pub const SPANISH: &str = include_str!("../../cards/languages/es.json");
pub const INDONESIAN: &str = include_str!("../../cards/languages/id.json");

#[test]
fn r10100000_said_reads_a_composed_sentence_and_refuses_an_unknown_value() {
    ready();
    let spanish = Language::parse(SPANISH).expect("es.json");
    let indonesian = Language::parse(INDONESIAN).expect("id.json");
    let readers = [
        Words::new(Locale::ZhCn),
        Words::of(Locale::Es, Some(&spanish)),
        Words::of(Locale::Id, Some(&indonesian)),
    ];
    let rows: Vec<(&str, [&str; 3])> = vec![
        (
            "Big Felinor 3/10, ? | Tempo Timmy 3/3",
            [
                "大猫族 3/10、? | 节奏提米 3/3",
                "Gran Felinor 3/10, ? | Tempo Timmy 3/3",
                "Felinor Besar 3/10, ? | Tempo Timmy 3/3",
            ],
        ),
        ("Pointmaster: Destroy", ["锋芒大师：消灭", "Maestro de la punta: Destruir", "Ahli Poin: Hancurkan"]),
        ("Radiant Pointmaster", ["光辉锋芒大师", "Maestro de la punta Radiante", "Ahli Poin Bercahaya"]),
        ("Destroy in 1 turn", ["1个回合后：消灭", "Destruir en 1 turno", "Hancurkan dalam 1 giliran"]),
        ("Destroy in 3 turns", ["3个回合后：消灭", "Destruir en 3 turnos", "Hancurkan dalam 3 giliran"]),
        ("Divine Shield, Armor 2", ["圣盾、护甲2", "Escudo divino, Armadura 2", "Perisai Suci, Zirah 2"]),
        (
            "Plagiarized: Radiant Pointmaster",
            ["抄袭：光辉锋芒大师", "Plagio: Maestro de la punta Radiante", "Jiplakan: Ahli Poin Bercahaya"],
        ),
        (
            "Destroy: Pointmaster, The Coin or Rush",
            [
                "消灭：锋芒大师、幸运币或突袭",
                "Destruir: Maestro de la punta, La moneda o Embestir",
                "Hancurkan: Ahli Poin, Koin atau Serbu",
            ],
        ),
        (
            "Deal 2 damage to all enemies. Discover a Spell. It costs (2) less",
            [
                "对所有敌人造成2点伤害。发现一张法术牌。其法力值消耗减少(2)点",
                "Inflige 2 de daño a todos los enemigos. Descubre un Hechizo. Cuesta (2) menos",
                "Berikan 2 kerusakan ke semua musuh. Temukan satu Sihir. Biayanya (2) lebih murah",
            ],
        ),
    ];
    for (english, want) in rows {
        let read = readers.map(|words| words.said(english));
        assert_eq!(read, want.map(|text| Some(text.to_string())), "{english}");
    }
    // A name the game does not know, alone or anywhere in a sentence, is a player's.
    for stranger in
        ["Quilby", "Quilby: Destroy", "Destroy: Quilby", "Quilby, Destroy", "Quilby ×2", "Quilby now"]
    {
        for words in readers {
            assert_eq!(words.said(stranger), None, "{stranger}");
        }
    }
    // A value never takes the mark that ends the sentence, which would leave an English stop in a Chinese one.
    for stop in ["Armor 3.", "Your Units have +2/+2.", "Destroy, 3:"] {
        assert_eq!(readers[0].said(stop), None, "{stop}");
    }
    assert_eq!(Words::new(Locale::En).said("Destroy"), None, "English has nothing to look up");
}
