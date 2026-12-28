//! Writes `crates/cards/flavour.json`, `crates/cards/chinese.json` and `apps/web/src/audio/voice-text.json`
//! from `crates/cards/card-text.yaml` (#2498), the one file a person edits for a card's words other than
//! its rules: flavour and artist (R660), voice lines (R655, R1088, R1448), Chinese (R1303) and the
//! portraits' emote lines (R644). No pure crate parses YAML (CLAUDE.md rule 4), so `jackioh-cards`
//! compiles in the two JSON files and the client bundles all three. The export fails when a file differed
//! from what the YAML makes, having rewritten it: commit the result. Each file's `"//"` key says where it
//! comes from; its readers skip it.

use indexmap::IndexMap;
use jackioh_cards::CATALOG;
use serde::{Deserialize, Serialize};

#[path = "../src/json_layout.rs"]
mod json_layout;

/// R9599000: the language files, shared with `cargo jackioh translations`.
#[path = "../src/languages.rs"]
mod languages;

/// R9596000: every other language's card words, a file each.
mod language_data;

const YAML: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../cards/card-text.yaml");

/// R660: the flavour sidecar, read by the client's `flavour.ts`.
const FLAVOUR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../cards/flavour.json");

/// R1303: the Chinese sidecar, read by the client's `chinese.ts`.
const CHINESE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../cards/chinese.json");

/// R655, R644: the voice lines, which the client's `voiceData.ts` and `gen-voice.mjs` read.
const VOICE_TEXT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../apps/web/src/audio/voice-text.json"
);

const HEADER: &str = "Generated from crates/cards/card-text.yaml by crates/tools/tests/export_card_text.rs. Do not edit: change the YAML, then run cargo test -p jackioh-tools --test export_card_text.";

const EMOTES: &str = "emotes";

/// R5194002: the cards' sounds, whose `whenever` hooks are held to the scripts' triggers.
const CARD_AUDIO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../apps/web/src/audio/card-audio.json5"
);
/// R5194002: the line that opens `card-audio.json5`'s cards section, and the prefix of the one closing it.
const CARD_AUDIO_OPEN: &str = "  cards: {";
const CARD_AUDIO_CLOSE: &str = "  }";
/// R5194002: an entry's opening line, and its `whenever` hook.
const CARD_AUDIO_ENTRY: &str = "    \"";
const CARD_AUDIO_WHENEVER: &str = "      whenever:";

/// One card's entry; an unknown field is refused, so a misspelling is never dropped.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CardText {
    flavour: Option<String>,
    artist: Option<String>,
    voice: Option<Voice>,
    zh: Option<Chinese>,
}

/// A card's voice lines by hook: a trigger's a list (R1088), the recurring hooks' (CARD_HOOKS in
/// `apps/web/src/audio/constants.ts`) a pool when a list (R5188000); the hooks R5189000 marks are keyed by
/// `hookResolving` name (R5189001).
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Voice {
    #[serde(skip_serializing_if = "Option::is_none")]
    play: Option<Line>,
    #[serde(skip_serializing_if = "Option::is_none")]
    attack: Option<Line>,
    #[serde(skip_serializing_if = "Option::is_none")]
    death: Option<Line>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cast: Option<Line>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trigger: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    start_of_turn: Option<Line>,
    #[serde(skip_serializing_if = "Option::is_none")]
    end_of_turn: Option<Line>,
    #[serde(skip_serializing_if = "Option::is_none")]
    whenever: Option<Line>,
    #[serde(skip_serializing_if = "Option::is_none")]
    activate: Option<Line>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hurt: Option<Line>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hit: Option<Line>,
    #[serde(skip_serializing_if = "Option::is_none")]
    on_play_hook: Option<Line>,
    #[serde(skip_serializing_if = "Option::is_none")]
    when_attacks: Option<Line>,
    #[serde(skip_serializing_if = "Option::is_none")]
    after_attack: Option<Line>,
    #[serde(skip_serializing_if = "Option::is_none")]
    after_attacked: Option<Line>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ally_attacked: Option<Line>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ally_attack: Option<Line>,
    #[serde(skip_serializing_if = "Option::is_none")]
    start_of_game: Option<Line>,
    #[serde(skip_serializing_if = "Option::is_none")]
    enters_hand: Option<Line>,
    #[serde(skip_serializing_if = "Option::is_none")]
    delayed: Option<Line>,
}

/// R5188000: a hook's words: one line, or a pool the client picks from.
#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Line {
    One(String),
    Pool(Vec<String>),
}

/// A card's Chinese text, with its preview labels' templates (R280).
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Chinese {
    name: String,
    base: String,
    radiant: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    previews: Option<IndexMap<String, String>>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Emote {
    greetings: String,
    well_played: String,
    oops: String,
    thanks: String,
    threaten: String,
}

#[derive(Serialize)]
struct Flavour<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    flavour: Option<&'a String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    artist: Option<&'a String>,
}

#[derive(Serialize)]
struct Sidecar<'a, T> {
    #[serde(rename = "//")]
    header: &'a str,
    #[serde(flatten)]
    entries: IndexMap<&'a str, T>,
}

#[derive(Serialize)]
struct VoiceText<'a> {
    #[serde(rename = "//")]
    header: &'a str,
    cards: IndexMap<&'a str, &'a Voice>,
    emotes: &'a IndexMap<String, Emote>,
}

type Cards = IndexMap<String, CardText>;
type Emotes = IndexMap<String, Emote>;

/// The YAML's cards, by id in its order, and its portraits; a bad key or entry is an error naming both.
fn parse(text: &str) -> Result<(Cards, Emotes), String> {
    let root: yaml_serde::Mapping =
        yaml_serde::from_str(text).map_err(|error| format!("card-text.yaml: {error}"))?;
    let mut cards = Cards::new();
    let mut emotes = None;
    for (key, value) in root {
        let Some(id) = key.as_str() else {
            return Err(format!(
                "card-text.yaml: {key:?}: a key must be a card's id or {EMOTES}"
            ));
        };
        if id == EMOTES {
            emotes = Some(
                yaml_serde::from_value(value).map_err(|error| format!("card-text.yaml: {id}: {error}"))?,
            );
        } else {
            let entry =
                yaml_serde::from_value(value).map_err(|error| format!("card-text.yaml: {id}: {error}"))?;
            cards.insert(id.to_string(), entry);
        }
    }
    let emotes = emotes.ok_or_else(|| format!("card-text.yaml: no {EMOTES} section"))?;
    Ok((cards, emotes))
}

fn shipped() -> (Cards, Emotes) {
    let text = std::fs::read_to_string(YAML).unwrap_or_else(|error| panic!("{YAML}: {error}"));
    parse(&text).unwrap_or_else(|error| panic!("{error}"))
}

/// R5289000: the sidecars' record depth, `format_json.rs`'s `SIDECAR_DEPTH`, held by `format-json --check`.
const SIDECAR_DEPTH: usize = 1;

fn pretty(value: &impl Serialize) -> String {
    let text = serde_json::to_string_pretty(value).unwrap_or_else(|error| panic!("card-text.yaml: {error}"));
    format!("{text}\n")
}

/// `value` as `flavour.json` and `chinese.json` hold it: a record per line, `depth` down (R5289000).
fn records(value: &impl Serialize, depth: usize) -> String {
    let text = serde_json::to_string(value).unwrap_or_else(|error| panic!("card-text.yaml: {error}"));
    json_layout::layout(&text, depth)
}

fn render() -> [(&'static str, String); 3] {
    let (cards, emotes) = shipped();
    let flavour = Sidecar {
        header: HEADER,
        entries: cards
            .iter()
            .filter(|(_, card)| card.flavour.is_some() || card.artist.is_some())
            .map(|(id, card)| {
                let entry = Flavour {
                    flavour: card.flavour.as_ref(),
                    artist: card.artist.as_ref(),
                };
                (id.as_str(), entry)
            })
            .collect(),
    };
    let chinese = Sidecar {
        header: HEADER,
        entries: cards
            .iter()
            .filter_map(|(id, card)| Some((id.as_str(), card.zh.as_ref()?)))
            .collect(),
    };
    let voice_text = VoiceText {
        header: HEADER,
        cards: cards
            .iter()
            .filter_map(|(id, card)| Some((id.as_str(), card.voice.as_ref()?)))
            .collect(),
        emotes: &emotes,
    };
    [
        (FLAVOUR, records(&flavour, SIDECAR_DEPTH)),
        (CHINESE, records(&chinese, SIDECAR_DEPTH)),
        (VOICE_TEXT, pretty(&voice_text)),
    ]
}

#[test]
fn export_card_text() {
    let mut stale: Vec<&str> = Vec::new();
    for (path, text) in render() {
        let current = std::fs::read_to_string(path).unwrap_or_default();
        if current != text {
            std::fs::write(path, &text).unwrap_or_else(|error| panic!("{path}: {error}"));
            stale.push(path);
        }
    }
    assert!(
        stale.is_empty(),
        "{stale:?} differed from what crates/cards/card-text.yaml generates; this run rewrote them: commit the result"
    );
}

#[test]
fn r660_r1303_every_catalog_card_and_token_has_an_entry_in_catalog_order_with_its_name_in_a_comment() {
    let text = std::fs::read_to_string(YAML).unwrap_or_else(|error| panic!("{YAML}: {error}"));
    let tops: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with([' ', '#']))
        .collect();
    let emotes_line = format!("{EMOTES}:");
    assert_eq!(
        tops.last(),
        Some(&emotes_line.as_str()),
        "the {EMOTES} section comes last"
    );
    let mut wrong: Vec<String> = Vec::new();
    let mut ids: Vec<&str> = Vec::new();
    for line in &tops[..tops.len() - 1] {
        let Some((id, name)) = line.split_once(": # ") else {
            wrong.push(format!("{line:?}: not `<id>: # <the card's name>`"));
            continue;
        };
        ids.push(id);
        match CATALOG.get(id) {
            Some(card) if card.name == name => {}
            Some(card) => wrong.push(format!("{id}: comment {name:?}, catalog name {:?}", card.name)),
            None => wrong.push(format!("{id}: not a catalog card or token")),
        }
    }
    assert_eq!(
        wrong,
        Vec::<String>::new(),
        "`cargo jackioh names` rewrites the comments"
    );
    let catalog: Vec<&str> = CATALOG.keys().map(String::as_str).collect();
    assert_eq!(
        ids, catalog,
        "one entry per catalog card and token, in catalog order"
    );
    let (cards, _) = shipped();
    assert_eq!(
        cards.keys().map(String::as_str).collect::<Vec<_>>(),
        ids,
        "the parsed ids are the commented ones"
    );
}

#[test]
fn a_misspelled_field_fails_naming_its_card() {
    let error = parse("core-001: # Big D-fender\n  flavor: x\nemotes: {}\n")
        .err()
        .unwrap_or_default();
    assert!(
        error.contains("core-001") && error.contains("unknown field `flavor`"),
        "{error}"
    );
    let twice = parse("core-001:\n  flavour: x\ncore-001:\n  flavour: y\nemotes: {}\n")
        .err()
        .unwrap_or_default();
    assert!(
        twice.contains("core-001"),
        "a key written twice is refused: {twice}"
    );
}

#[test]
fn r5188000_a_voice_takes_a_pool_on_any_hook_and_the_new_hooks() {
    let voice: Voice = yaml_serde::from_str("play: [a, b]\nhurt: c\n")
        .unwrap_or_else(|error| panic!("R5188000: a pool and a new hook parse: {error}"));
    assert_eq!(
        serde_json::to_string(&voice).unwrap_or_default(),
        r#"{"play":["a","b"],"hurt":"c"}"#,
        "R5188000: a pool stays a list and a single line a string"
    );
    let every: Voice =
        yaml_serde::from_str("startOfTurn: a\nendOfTurn: b\nwhenever: c\nactivate: [d, e]\nhit: f\n")
            .unwrap_or_else(|error| panic!("R5188000: every new hook parses by its camelCase name: {error}"));
    assert_eq!(
        serde_json::to_string(&every).unwrap_or_default(),
        r#"{"startOfTurn":"a","endOfTurn":"b","whenever":"c","activate":["d","e"],"hit":"f"}"#
    );
    let error = parse("core-001: # Big D-fender\n  voice:\n    whenevr: x\nemotes: {}\n")
        .err()
        .unwrap_or_default();
    assert!(
        error.contains("core-001") && error.contains("unknown field `whenevr`"),
        "R5188000: a misspelled hook is refused: {error}"
    );
}

#[test]
fn r5189001_a_voice_takes_each_marked_hook_by_its_name() {
    let yaml = "onPlayHook: a\nwhenAttacks: b\nafterAttack: c\nafterAttacked: d\nallyAttacked: e\nallyAttack: f\nstartOfGame: g\nentersHand: h\ndelayed: [i, j]\n";
    let voice: Voice = yaml_serde::from_str(yaml)
        .unwrap_or_else(|error| panic!("R5189001: every marked hook parses by its name: {error}"));
    assert_eq!(
        serde_json::to_string(&voice).unwrap_or_default(),
        r#"{"onPlayHook":"a","whenAttacks":"b","afterAttack":"c","afterAttacked":"d","allyAttacked":"e","allyAttack":"f","startOfGame":"g","entersHand":"h","delayed":["i","j"]}"#,
        "R5189001: each keeps its name and a pool stays a list"
    );
}

/// R6718000: whether a Classic or Classic+ card (tokens included) gives `play` as a pool.
fn classic_play_is_pooled(id: &str, card: &CardText) -> bool {
    let classic = id.starts_with("classic-") || id.starts_with("classicplus-");
    let pooled = matches!(
        card.voice.as_ref().and_then(|voice| voice.play.as_ref()),
        Some(Line::Pool(_))
    );
    classic && pooled
}

#[test]
fn r6718000_classic_and_classicplus_keep_their_single_original_play_line() {
    let (cards, _) = shipped();
    let pooled: Vec<String> = cards
        .iter()
        .filter(|(id, card)| classic_play_is_pooled(id, card))
        .map(|(id, _)| id.clone())
        .collect();
    assert!(
        pooled.is_empty(),
        "R6718000: a Classic or Classic+ card's play hook never takes a pool: {}",
        pooled.join(", ")
    );
    let text = std::fs::read_to_string(VOICE_TEXT).unwrap_or_else(|error| panic!("{VOICE_TEXT}: {error}"));
    let json: serde_json::Value =
        serde_json::from_str(&text).unwrap_or_else(|error| panic!("{VOICE_TEXT}: {error}"));
    let no_cards = serde_json::Map::new();
    let voice_cards = json
        .get("cards")
        .and_then(|cards| cards.as_object())
        .unwrap_or(&no_cards);
    let listed: Vec<String> = voice_cards
        .iter()
        .filter(|(id, entry)| {
            entry.get("play").is_some_and(|play| play.is_array())
                && (id.starts_with("classic-") || id.starts_with("classicplus-"))
        })
        .map(|(id, _)| id.clone())
        .collect();
    assert!(
        listed.is_empty(),
        "R6718000: voice-text.json gives no Classic or Classic+ card's play as a list: {}",
        listed.join(", ")
    );
}

#[test]
fn r4996000_pip_names_the_plan_in_every_locale() {
    // R4996000: S+ #94 PIP.
    const ID: &str = "stinkyscapeplus-094";
    const TERMS: &[(&str, &str)] = &[("en", "performance improvement plan"), ("zh", "绩效改进计划")];
    const NOT_WORDS: &[&str] = &["enhancement", "PEP", "performance plan"];
    const META: &[&str] = &["flavour", "artist", "voice"];
    let term = |locale: &str| {
        TERMS
            .iter()
            .find(|(code, _)| *code == locale)
            .unwrap_or_else(|| panic!("R4996000: no term for locale {locale:?}: add its row to TERMS"))
            .1
    };
    let card = &CATALOG[ID];
    for face in [&card.base.text, &card.radiant.text] {
        assert!(
            face.contains(term("en")),
            "R4996000: {face:?} lacks the plan's name"
        );
        for other in NOT_WORDS {
            assert!(!face.contains(other), "R4996000: {face:?} says it as {other:?}");
        }
    }
    let text = std::fs::read_to_string(YAML).unwrap_or_else(|error| panic!("{YAML}: {error}"));
    let root: yaml_serde::Mapping =
        yaml_serde::from_str(&text).unwrap_or_else(|error| panic!("card-text.yaml: {error}"));
    let entry = root
        .get(yaml_serde::Value::String(ID.to_string()))
        .unwrap_or_else(|| panic!("card-text.yaml: no {ID} entry"));
    let entry = entry
        .as_mapping()
        .unwrap_or_else(|| panic!("card-text.yaml: {ID} is not a mapping"));
    let mut seen: Vec<&str> = vec!["en"];
    for (key, value) in entry {
        let Some(field) = key.as_str() else { continue };
        if META.contains(&field) {
            continue;
        }
        let faces = value
            .as_mapping()
            .unwrap_or_else(|| panic!("card-text.yaml: {ID}.{field} is not a locale"));
        let get = |face: &str| {
            faces
                .get(yaml_serde::Value::String(face.to_string()))
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| panic!("card-text.yaml: {ID}.{field} has no {face}"))
        };
        for face in [get("base"), get("radiant")] {
            assert!(
                face.contains(term(field)),
                "R4996000: {ID}.{field} lacks its term"
            );
        }
        seen.push(field);
    }
    let mut want: Vec<&str> = TERMS.iter().map(|(code, _)| *code).collect();
    seen.sort_unstable();
    want.sort_unstable();
    assert_eq!(seen, want, "R4996000: locales shown and locales in TERMS differ");
}

/// R5194002: the ids of `audio`'s cards that give `whenever` a sound.
fn whenever_cards(audio: &str) -> Vec<String> {
    let mut inside = false;
    let mut id: Option<String> = None;
    let mut out: Vec<String> = Vec::new();
    for line in audio.lines() {
        if !inside {
            inside = line == CARD_AUDIO_OPEN;
            continue;
        }
        if line.starts_with(CARD_AUDIO_CLOSE) && !line.starts_with(CARD_AUDIO_ENTRY) {
            break;
        }
        if let Some(rest) = line.strip_prefix(CARD_AUDIO_ENTRY) {
            id = rest.split('"').next().map(str::to_string);
        } else if line.starts_with(CARD_AUDIO_WHENEVER) {
            out.extend(id.clone());
        }
    }
    out
}

/// R5194002: one entry per trigger of a card with a `whenever` sound but no `when`, or per such card
/// with no script registered.
fn whenever_without_condition(audio: &str) -> Vec<String> {
    jackioh_cards::register_all();
    let mut problems: Vec<String> = Vec::new();
    for id in whenever_cards(audio) {
        let Some(scripts) = jackioh_engine::scripts::registered_entry(&id) else {
            problems.push(format!("{id}: no script is registered"));
            continue;
        };
        for (face, script) in [("base", &scripts.base), ("radiant", &scripts.radiant)] {
            let triggers = script
                .triggers
                .iter()
                .chain(&script.hand_triggers)
                .chain(&script.deck_triggers)
                .chain(&script.graveyard_triggers);
            for trigger in triggers.filter(|trigger| trigger.when.is_none()) {
                problems.push(format!("{id} ({face}): trigger {} has no when", trigger.id));
            }
        }
    }
    problems
}

#[test]
fn r5194002_a_whenever_sound_sits_only_on_triggers_that_declare_their_condition() {
    let fixture = format!(
        "{CARD_AUDIO_OPEN}\n    \"meditative-069\": {{ // The Maestro\n{CARD_AUDIO_WHENEVER} {{ effect: \"tickTock\" }},\n    }},\n    \"meditative-002\": {{ // Rampaging Rhino\n{CARD_AUDIO_WHENEVER} {{ effect: \"discardRelease\" }},\n    }},\n{CARD_AUDIO_CLOSE},\n    \"core-091\": {{\n{CARD_AUDIO_WHENEVER} {{ effect: \"sporePuff\" }},\n"
    );
    assert_eq!(
        whenever_cards(&fixture),
        ["meditative-069", "meditative-002"],
        "R5194002: the scan reads each entry's whenever within the cards section alone"
    );
    assert_eq!(
        whenever_without_condition(&fixture),
        [
            "meditative-069 (base): trigger maestro-mana-spent has no when",
            "meditative-069 (radiant): trigger maestro-mana-spent has no when",
        ],
        "R5194002: The Maestro checks its spender inside its handler, so a whenever sound would play on every ManaSpent"
    );
    let audio = std::fs::read_to_string(CARD_AUDIO).unwrap_or_else(|error| panic!("{CARD_AUDIO}: {error}"));
    assert!(
        whenever_cards(&audio).iter().any(|id| id == "core-091"),
        "R5194002: the scan finds Fed Fauci's whenever in card-audio.json5"
    );
    assert_eq!(
        whenever_without_condition(&audio),
        Vec::<String>::new(),
        "R5194002: a whenever sound plays as its trigger's marker does, so each trigger of its card declares its condition in `when`"
    );
}

const SCRIPTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../cards/src/scripts");

/// R5191001: the effect builders whose summons carry their source card as `sourceId`
/// (`crates/engine/src/effects/summon.rs`, `anomaly.rs`, `starships.rs`); the client speaks a trigger line
/// only for a summon that names its source (R1088, `apps/web/src/audio/cues.ts` `summonCues`).
const SOURCED_SUMMONS: [&str; 4] = [
    "summon_pile",
    "summon_random_from_hand",
    "replace_board",
    "summon_starships",
];

fn script_files(dir: &std::path::Path, out: &mut Vec<String>) {
    let entries = std::fs::read_dir(dir).unwrap_or_else(|error| panic!("{}: {error}", dir.display()));
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            script_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(
                std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display())),
            );
        }
    }
}

/// R5191001: each id of `voiced` whose script calls none of `SOURCED_SUMMONS` outside a line comment, or
/// that has no script.
fn unsourced_triggers(voiced: &[&str], scripts: &[String]) -> Vec<String> {
    voiced
        .iter()
        .filter(|id| {
            let marker = format!("pub const ID: &str = \"{id}\";");
            let Some(script) = scripts.iter().find(|text| text.contains(&marker)) else {
                return true;
            };
            let code: String = script
                .lines()
                .map(|line| line.split("//").next().unwrap_or_default())
                .collect::<Vec<_>>()
                .join("\n");
            !SOURCED_SUMMONS
                .iter()
                .any(|name| code.contains(&format!("{name}(")))
        })
        .map(|id| (*id).to_string())
        .collect()
}

#[test]
fn r5191001_a_trigger_line_belongs_only_to_a_card_whose_summons_name_their_source() {
    let (cards, _) = shipped();
    let voiced: Vec<&str> = cards
        .iter()
        .filter(|(_, card)| card.voice.as_ref().is_some_and(|voice| voice.trigger.is_some()))
        .map(|(id, _)| id.as_str())
        .collect();
    assert!(
        !voiced.is_empty(),
        "R5191001: some card still speaks a trigger line (meditative-063)"
    );
    let mut scripts = Vec::new();
    script_files(std::path::Path::new(SCRIPTS), &mut scripts);
    assert_eq!(
        unsourced_triggers(&voiced, &scripts),
        Vec::<String>::new(),
        "R5191001: these cards' trigger lines can never play, since none of their summons names its source ({SOURCED_SUMMONS:?}): give the words to a hook the card has"
    );
}

#[test]
fn r5191001_the_scan_finds_a_trigger_line_on_a_summon_with_no_source() {
    let scripts = vec![
        "pub const ID: &str = \"x-001\";\nfn s() { summon_random_from_hand(args) }\n".to_string(),
        "pub const ID: &str = \"x-002\";\nfn s() { summon(args) }\n// not summon_pile(args)\n".to_string(),
    ];
    assert_eq!(
        unsourced_triggers(&["x-001", "x-002", "x-003"], &scripts),
        vec!["x-002".to_string(), "x-003".to_string()],
        "R5191001: a plain summon, a builder named only in a comment and a card with no script are named"
    );
}
