//! B3.4, R386; R1320: face marks present Degrade and Upgrade as Nerf and Buff while verdict data keeps the
//! engine's words. Compare `tuning` and `params` with the public catalog only (SPEC §10.8; CLAUDE.md rule 7).
//! Stats and keywords use their player-facing direction, declared numbers `better` (B3.4 rule 5); constants
//! set outright are neither better nor worse. `filled_text` fills a text as the engine's `fill_params` does.
//! `upgrade_lines` words a Buffed Marketplace offer's Buffs, one line each (R7580003).

use indexmap::IndexMap;
use jackioh_engine::params::tuned_value;
use jackioh_engine::wire::{
    CardDef, Keyword, KeywordKind, MarketUpgradeView, Param, ParamBetter, Tuning, TuningChange, keyword_key,
};

use super::chinese::{list_separator, reader_keyword};
use super::fused::{FUSED_LINE, is_fused, leaves_of};
use super::language::Tongue;
use super::types::{FaceTuning, TuneChange, TuneVerdict, Way};
use super::words::Words;

/// §6.3: a numbered keyword or X is better higher, except these, which are better lower.
const LESS_IS_BETTER: [&str; 1] = ["Tribute"];

pub const MINUS: &str = "\u{2212}";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TunedRange {
    pub start: usize,
    pub end: usize,
    pub key: String,
    pub printed: i32,
    pub way: Way,
    /// R8393000: the part Spell Damage adds.
    pub spell_damage: Option<i32>,
}

fn way_of(delta: i32, less_is_better: bool) -> Way {
    if (delta > 0) != less_is_better {
        Way::Better
    } else {
        Way::Worse
    }
}

fn params_of(def: Option<&CardDef>) -> &[Param] {
    def.and_then(|def| def.params.as_deref()).unwrap_or(&[])
}

fn verdict_glyph(verdict: TuneVerdict) -> &'static str {
    match verdict {
        TuneVerdict::Upgraded => "▲",
        TuneVerdict::Degraded => "▼",
        TuneVerdict::Tuned => "◆",
    }
}

/// The word each verdict is printed with: Buffed and Nerfed (R1320).
pub fn verdict_word(verdict: TuneVerdict) -> &'static str {
    match verdict {
        TuneVerdict::Upgraded => "Buffed",
        TuneVerdict::Degraded => "Nerfed",
        TuneVerdict::Tuned => "Tuned",
    }
}

fn verdict_of(changes: &[TuneChange]) -> TuneVerdict {
    let ways: Vec<Option<Way>> = changes
        .iter()
        .map(|change| match change {
            TuneChange::Set { .. } => None,
            TuneChange::Stat { way, .. }
            | TuneChange::Keyword { way, .. }
            | TuneChange::Count { way, .. }
            | TuneChange::Number { way, .. } => Some(*way),
        })
        .collect();
    if ways.iter().all(|way| *way == Some(Way::Better)) {
        TuneVerdict::Upgraded
    } else if ways.iter().all(|way| *way == Some(Way::Worse)) {
        TuneVerdict::Degraded
    } else {
        TuneVerdict::Tuned
    }
}

fn key_words(words: Words, key: &str) -> String {
    let mut spaced = String::new();
    let chars: Vec<char> = key.chars().collect();
    for (at, c) in chars.iter().enumerate() {
        if at > 0
            && c.is_ascii_uppercase()
            && (chars[at - 1].is_ascii_lowercase() || chars[at - 1].is_ascii_digit())
        {
            spaced.push(' ');
        }
        spaced.extend(c.to_lowercase());
    }
    let mut capital = String::new();
    let mut rest = spaced.chars();
    if let Some(first) = rest.next() {
        capital.extend(first.to_uppercase());
    }
    capital.extend(rest);
    words.say(&capital)
}

fn signed(delta: i32) -> String {
    if delta > 0 {
        format!("+{delta}")
    } else {
        format!("{MINUS}{}", delta.abs())
    }
}

pub fn change_words(words: Words, change: &TuneChange) -> String {
    words.whole(|words| change_sentence(words, change))
}

fn change_sentence(words: Words, change: &TuneChange) -> String {
    match change {
        TuneChange::Stat { stat, delta, .. } => {
            let english = if stat == "attack" {
                "{delta} Attack"
            } else {
                "{delta} Health"
            };
            words.say_with(english, &[("delta", signed(*delta))])
        }
        TuneChange::Keyword { keyword, added, .. } => {
            let english = if *added {
                "Gained {keyword}"
            } else {
                "Lost {keyword}"
            };
            words.say_with(english, &[("keyword", reader_keyword(words, keyword))])
        }
        TuneChange::Count { key, delta, .. } => format!("{} {}", reader_keyword(words, key), signed(*delta)),
        TuneChange::Number {
            key, printed, value, ..
        } => format!("{} {printed} → {value}", key_words(words, key)),
        TuneChange::Set { key, value } => words.say_with(
            "{label} set to {value}",
            &[("label", key_words(words, key)), ("value", value.to_string())],
        ),
    }
}

/// R7580003: one line a Buff of a Marketplace offer, in the order its buy lands them, each as a face words a
/// change (`change_words`): a stat a part, a keyword gained or lost a part each (one multiplied Upgrade moves
/// several), an X by its step, a declared number from its value before to after; parts joined as a face's
/// summary joins them, and a Buff that moved nothing "No change". Every Buff is an Upgrade, so each part is
/// better.
pub fn upgrade_lines(words: Words, upgrades: &[MarketUpgradeView]) -> Vec<String> {
    upgrades
        .iter()
        .map(|upgrade| words.whole(|words| upgrade_line(words, upgrade)))
        .collect()
}

fn upgrade_line(words: Words, upgrade: &MarketUpgradeView) -> String {
    let parts: Vec<String> = upgrade_parts(upgrade)
        .iter()
        .map(|part| match part {
            Ok(change) => change_words(words, change),
            Err((label, delta)) => format!("{} {}", words.say(label), signed(*delta)),
        })
        .collect();
    if parts.is_empty() {
        words.say("No change")
    } else {
        parts.join(list_separator(words))
    }
}

/// A Buff's parts: a face's change, or a label and a step for a change no face marks (its cost, its Plague
/// Counters).
fn upgrade_parts(upgrade: &MarketUpgradeView) -> Vec<Result<TuneChange, (&'static str, i32)>> {
    let way = Way::Better;
    match &upgrade.change {
        TuningChange::Stats { attack, health } => [("attack", *attack), ("health", *health)]
            .into_iter()
            .filter(|(_, delta)| *delta != 0)
            .map(|(stat, delta)| {
                Ok(TuneChange::Stat {
                    stat: stat.to_string(),
                    delta,
                    way,
                })
            })
            .collect(),
        TuningChange::Keyword { keyword, added, also } => std::iter::once(keyword)
            .chain(also.iter().flatten())
            .map(|keyword| {
                Ok(TuneChange::Keyword {
                    keyword: keyword_key(keyword),
                    added: *added,
                    way,
                })
            })
            .collect(),
        TuningChange::X { key, delta } => vec![Ok(TuneChange::Count {
            key: key.clone(),
            delta: *delta,
            way,
        })],
        TuningChange::Number { key, delta } => match (upgrade.from, upgrade.to) {
            (Some(printed), Some(value)) => vec![Ok(TuneChange::Number {
                key: key.clone(),
                printed,
                value,
                way,
            })],
            _ => vec![Ok(TuneChange::Count {
                key: key.clone(),
                delta: *delta,
                way,
            })],
        },
        TuningChange::Cost { delta } => vec![Err(("Cost", *delta))],
        TuningChange::Plague { delta } => vec![Err(("Plague Counters", *delta))],
        TuningChange::None => Vec::new(),
    }
}

/// B3.4, R386: what changed on a card, from its view's `tuning` and `params` against its printed face. `None`
/// when nothing did.
pub fn face_tuning(
    words: Words,
    def: Option<&CardDef>,
    radiant: bool,
    tuning: Option<&Tuning>,
    values: Option<&IndexMap<String, i32>>,
) -> Option<FaceTuning> {
    let mut changes: Vec<TuneChange> = Vec::new();
    let (mut attack, mut health) = (None, None);

    for (stat, delta) in [
        ("attack", tuning.and_then(|t| t.attack)),
        ("health", tuning.and_then(|t| t.health)),
    ] {
        let delta = delta.unwrap_or(0);
        if delta == 0 {
            continue;
        }
        let way = way_of(delta, false);
        if stat == "attack" {
            attack = Some(way);
        } else {
            health = Some(way);
        }
        changes.push(TuneChange::Stat {
            stat: stat.to_string(),
            delta,
            way,
        });
    }

    let added: Vec<Keyword> = tuning.and_then(|t| t.add_keywords.clone()).unwrap_or_default();
    let removed: Vec<KeywordKind> = tuning.and_then(|t| t.remove_keywords.clone()).unwrap_or_default();
    for keyword in &added {
        changes.push(TuneChange::Keyword {
            keyword: keyword_key(keyword),
            added: true,
            way: Way::Better,
        });
    }
    for kind in &removed {
        changes.push(TuneChange::Keyword {
            keyword: kind.as_str().to_string(),
            added: false,
            way: Way::Worse,
        });
    }

    for (key, delta) in tuning.and_then(|t| t.x.as_ref()).into_iter().flatten() {
        if *delta == 0 {
            continue;
        }
        changes.push(TuneChange::Count {
            key: key.clone(),
            delta: *delta,
            way: way_of(*delta, LESS_IS_BETTER.contains(&key.as_str())),
        });
    }

    let declared = params_of(def);
    for param in declared {
        let Some(value) = values.and_then(|values| values.get(&param.key)).copied() else {
            continue;
        };
        let printed = if radiant { param.radiant } else { param.base };
        if value == printed {
            continue;
        }
        changes.push(TuneChange::Number {
            key: param.key.clone(),
            printed,
            value,
            way: way_of(value - printed, param.better == ParamBetter::Down),
        });
    }

    for (key, value) in tuning.and_then(|t| t.set.as_ref()).into_iter().flatten() {
        if declared.iter().any(|param| &param.key == key) {
            continue;
        }
        changes.push(TuneChange::Set {
            key: key.clone(),
            value: *value,
        });
    }

    if changes.is_empty() {
        return None;
    }
    let verdict = verdict_of(&changes);
    let change_words: Vec<String> = changes
        .iter()
        .map(|change| self::change_words(words, change))
        .collect();
    let summary = words.whole(|words| {
        let said: Vec<String> = changes
            .iter()
            .map(|change| self::change_words(words, change))
            .collect();
        words.say_with(
            "{verdict}: {changes}",
            &[
                ("verdict", words.say(verdict_word(verdict))),
                ("changes", said.join(list_separator(words))),
            ],
        )
    });
    Some(FaceTuning {
        verdict,
        glyph: verdict_glyph(verdict).to_string(),
        word: words.say(verdict_word(verdict)),
        changes,
        change_words,
        summary,
        attack,
        health,
        added,
        removed,
    })
}

/// A moved number's tooltip: "Better than printed: 2" (the number bare, since "(2)" reads as a cost, R432).
pub fn tuned_title(words: Words, way: Way, printed: i32) -> String {
    let english = if way == Way::Better {
        "Better than printed: {printed}"
    } else {
        "Worse than printed: {printed}"
    };
    words.say_with(english, &[("printed", printed.to_string())])
}

/// R8393000: `tuned_title`, its Spell Damage part after it.
pub fn number_title(words: Words, way: Way, printed: i32, value: i32, spell_damage: Option<i32>) -> String {
    words.whole(|words| number_sentence(words, way, printed, value, spell_damage))
}

fn number_sentence(words: Words, way: Way, printed: i32, value: i32, spell_damage: Option<i32>) -> String {
    let Some(raise) = spell_damage else {
        return tuned_title(words, way, printed);
    };
    let part = words.say_with("{delta} Spell Damage", &[("delta", signed(raise))]);
    if value - raise == printed {
        return part;
    }
    let moved = if value != printed { value - printed } else { raise };
    let less_is_better = (way == Way::Better) != (moved > 0);
    let tuned_way = way_of(value - raise - printed, less_is_better);
    format!("{} · {part}", tuned_title(words, tuned_way, printed))
}

/// The keys of every `{key}` and `{key|singular|plural}` in `text`, left to right, which the long
/// descriptions' check (R5693000, `long.rs`) holds against a card's declared numbers.
pub fn placeholder_keys(text: &str) -> Vec<&str> {
    placeholders(text).into_iter().map(|found| found.key).collect()
}

struct Placeholder<'t> {
    start: usize,
    end: usize,
    key: &'t str,
    words: Option<(&'t str, &'t str)>,
}

/// Every placeholder of `text`, left to right and never overlapping (B3.4 rule 5, R482): no `{` stands inside
/// a placeholder, so the search goes on from just after each brace.
fn placeholders(text: &str) -> Vec<Placeholder<'_>> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(offset) = text[at..].find('{') {
        let start = at + offset;
        at = start + 1;
        if !bytes.get(start + 1).is_some_and(u8::is_ascii_alphabetic) {
            continue;
        }
        let mut to = start + 2;
        while bytes.get(to).is_some_and(u8::is_ascii_alphanumeric) {
            to += 1;
        }
        let key = &text[start + 1..to];
        match bytes.get(to) {
            Some(b'}') => {
                found.push(Placeholder {
                    start,
                    end: to + 1,
                    key,
                    words: None,
                });
            }
            Some(b'|') => {
                let word = |from: usize| {
                    let mut end = from;
                    while bytes.get(end).is_some_and(|b| !matches!(b, b'|' | b'{' | b'}')) {
                        end += 1;
                    }
                    end
                };
                let one_end = word(to + 1);
                if bytes.get(one_end) != Some(&b'|') {
                    continue;
                }
                let many_end = word(one_end + 1);
                if bytes.get(many_end) != Some(&b'}') {
                    continue;
                }
                found.push(Placeholder {
                    start,
                    end: many_end + 1,
                    key,
                    words: Some((&text[to + 1..one_end], &text[one_end + 1..many_end])),
                });
            }
            _ => {}
        }
    }
    found
}

/// A text with its `{key}`s filled in as `fillParams` fills them, and where each number the view moved off
/// its printed value stands in the result (the digits alone), by character offsets.
pub fn filled_text_of(
    def: &CardDef,
    text: &str,
    radiant: bool,
    values: Option<&IndexMap<String, i32>>,
) -> (String, Vec<TunedRange>) {
    filled_text_raised(def, text, radiant, values, None)
}

/// R8393000: `filled_text_of` with `spell_damage` added to each marked number, marked moved.
pub fn filled_text_raised(
    def: &CardDef,
    text: &str,
    radiant: bool,
    values: Option<&IndexMap<String, i32>>,
    spell_damage: Option<i32>,
) -> (String, Vec<TunedRange>) {
    let raised: &[String] = def.spell_damage.as_deref().unwrap_or(&[]);
    // A definition with no numbers fills none: each placeholder is kept whole.
    let params = def.params.as_deref().unwrap_or(&[]);
    let mut out = String::new();
    let mut length = 0;
    let mut tuned = Vec::new();
    let mut from = 0;
    for found in placeholders(text) {
        let before = &text[from..found.start];
        out.push_str(before);
        length += before.chars().count();
        from = found.end;
        let Some(param) = params.iter().find(|candidate| candidate.key == found.key) else {
            let whole = &text[found.start..found.end];
            out.push_str(whole);
            length += whole.chars().count();
            continue;
        };
        let printed = if radiant { param.radiant } else { param.base };
        let tuned_value = values
            .and_then(|values| values.get(found.key))
            .copied()
            .unwrap_or(printed);
        let raise = spell_damage.filter(|raise| *raise != 0 && raised.iter().any(|key| key == found.key));
        let value = tuned_value.saturating_add(raise.unwrap_or(0));
        let digits = value.to_string();
        if value != printed || raise.is_some() {
            let less_is_better = param.better == ParamBetter::Down;
            let way = match raise {
                Some(raise) if value == printed => way_of(raise, less_is_better),
                _ => way_of(value - printed, less_is_better),
            };
            tuned.push(TunedRange {
                start: length,
                end: length + digits.len(),
                key: found.key.to_string(),
                printed,
                way,
                spell_damage: raise,
            });
        }
        out.push_str(&digits);
        length += digits.len();
        if let Some((one, many)) = found.words {
            let word = if value == 1 { one } else { many };
            out.push(' ');
            out.push_str(word);
            length += 1 + word.chars().count();
        }
    }
    out.push_str(&text[from..]);
    (out, tuned)
}

pub fn filled_text(
    def: &CardDef,
    radiant: bool,
    values: Option<&IndexMap<String, i32>>,
) -> (String, Vec<TunedRange>) {
    filled_face_text(def, radiant, values, None)
}

/// R8393000: `filled_text` with Spell Damage.
pub fn filled_face_text(
    def: &CardDef,
    radiant: bool,
    values: Option<&IndexMap<String, i32>>,
    spell_damage: Option<i32>,
) -> (String, Vec<TunedRange>) {
    let text = if radiant {
        &def.radiant.text
    } else {
        &def.base.text
    };
    filled_text_raised(def, text, radiant, values, spell_damage)
}

/// R5049000: the numbers a face fills a fused text with: the card's tuning, and the view's numbers by key;
/// `tongue` for a text joined from the parts' templates in other words (`Tongue::def`, R1301).
#[derive(Clone, Copy, Debug, Default)]
pub struct LiveNumbers<'a> {
    pub tuning: Option<&'a Tuning>,
    pub radiant: bool,
    pub values: Option<&'a IndexMap<String, i32>>,
    pub tongue: Tongue<'a>,
}

/// R5049000: `def`, a fused definition that declares no numbers (R77), with each part's `{key}`s filled with
/// that part's own numbers (R102) on the face it went in on (R469, R4334000). The first part to declare a key
/// prints the view's number for it on the face the card stands on, as the engine reads it (`params_view`
/// keeps the first declaration of each key); a later one its own declaration, as the card's tuning moves it
/// (`params::tuned_value`): two parts that declare one key, a Smoothie's Fig of Life and All Purpose Apple,
/// each print their own. A face whose text is not its parts' joined as the Fuse joins them (`fuse.rs`
/// `fused_face`), in `live.tongue`'s words (R1301) or in English, is left as it is; `None` for a
/// definition that declares numbers or is no fusion, and for one holding a part `lookup` cannot find.
pub fn with_part_numbers(
    def: &CardDef,
    lookup: &dyn Fn(&str) -> Option<CardDef>,
    live: LiveNumbers<'_>,
) -> Option<CardDef> {
    if def.params.is_some() || !is_fused(&def.id) {
        return None;
    }
    let leaves: Vec<(CardDef, bool)> = leaves_of(def, lookup)?
        .into_iter()
        .map(|leaf| lookup(&leaf.def_id).map(|part| (part, leaf.radiant)))
        .collect::<Option<_>>()?;
    let face_text = |radiant_face: bool, filled: bool, tongue: Tongue<'_>| -> String {
        let mut declared: Vec<&str> = Vec::new();
        leaves
            .iter()
            .map(|(part, forced)| {
                let radiant = radiant_face || *forced;
                let english = if radiant {
                    &part.radiant.text
                } else {
                    &part.base.text
                };
                let text = tongue.template(&part.id, radiant).unwrap_or(english);
                if !filled {
                    return text.to_string();
                }
                let values: IndexMap<String, i32> = part
                    .params
                    .iter()
                    .flatten()
                    .map(|param| {
                        let first = !declared.contains(&param.key.as_str());
                        let viewed = live
                            .values
                            .filter(|_| first && radiant_face == live.radiant)
                            .and_then(|values| values.get(&param.key))
                            .copied();
                        let value = viewed.unwrap_or_else(|| tuned_value(param, radiant, live.tuning));
                        (param.key.clone(), value)
                    })
                    .collect();
                declared.extend(part.params.iter().flatten().map(|param| param.key.as_str()));
                filled_text_of(part, text, radiant, Some(&values)).0
            })
            .collect::<Vec<_>>()
            .join(FUSED_LINE)
    };
    // R1301: a translated text is its parts' templates joined (`Tongue::def`), or, where a part has none,
    // the English as given.
    let tongues = [live.tongue, Tongue::English];
    let mut out = def.clone();
    for (radiant, text) in [(false, &mut out.base.text), (true, &mut out.radiant.text)] {
        if let Some(&tongue) = tongues
            .iter()
            .find(|&&tongue| face_text(radiant, false, tongue) == *text)
        {
            *text = face_text(radiant, true, tongue);
        }
    }
    Some(out)
}

/// R5049000, R5050000: `text` (one of `part`'s, or its Chinese template) filled with `part`'s own numbers on
/// the face `radiant` names, as `tuning` moves them.
fn own_numbers_text(part: &CardDef, text: &str, radiant: bool, tuning: Option<&Tuning>) -> String {
    let values: IndexMap<String, i32> = part
        .params
        .iter()
        .flatten()
        .map(|param| (param.key.clone(), tuned_value(param, radiant, tuning)))
        .collect();
    filled_text_of(part, text, radiant, Some(&values)).0
}

/// R5050000, R9157000: `def`, a card others were fused into (`fused.rs` `equipped_of`), printed as `host`, the
/// card it still is: the host's name, and on each face its text filled with its own numbers (R5049000) and
/// its keywords, so what the others lend reads as gained; its id, cost and stats stay the fusion's.
pub fn as_host(def: &CardDef, host: &CardDef, tuning: Option<&Tuning>) -> CardDef {
    let mut out = def.clone();
    out.name = host.name.clone();
    for (face, printed, radiant) in [
        (&mut out.base, &host.base, false),
        (&mut out.radiant, &host.radiant, true),
    ] {
        face.text = own_numbers_text(host, &printed.text, radiant, tuning);
        face.keywords = printed.keywords.clone();
    }
    out
}

pub fn fill_params_text(
    def: &CardDef,
    text: &str,
    radiant: bool,
    values: Option<&IndexMap<String, i32>>,
) -> String {
    filled_text_of(def, text, radiant, values).0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::face::types::Locale;

    fn def(text: &str) -> CardDef {
        let mut def: CardDef = serde_json::from_str(
            r#"{"id":"t-1","index":"1","name":"T","set":"Core","type":"Spell","tags":[],"rarity":"Common","token":false,"cost":1,
                "params":[{"key":"damage","base":2,"radiant":4,"better":"up"},{"key":"draw","base":1,"radiant":2,"better":"up"}],
                "base":{"keywords":[],"text":""},"radiant":{"keywords":[],"text":""}}"#,
        )
        .expect("a definition");
        def.base.text = text.to_string();
        def
    }

    fn values(pairs: &[(&str, i32)]) -> IndexMap<String, i32> {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_string(), *value))
            .collect()
    }

    fn upgrade(change: TuningChange, from: Option<i32>, to: Option<i32>) -> MarketUpgradeView {
        MarketUpgradeView { change, from, to }
    }

    #[test]
    fn r7580003_each_buff_of_an_offer_is_a_line_in_the_words_a_face_uses() {
        let taunt: Keyword = serde_json::from_str(r#"{"kind":"Taunt"}"#).expect("a keyword");
        let rush: Keyword = serde_json::from_str(r#"{"kind":"Rush"}"#).expect("a keyword");
        let upgrades = [
            upgrade(TuningChange::Stats { attack: 1, health: 0 }, None, None),
            upgrade(TuningChange::Stats { attack: 2, health: 2 }, None, None),
            upgrade(
                TuningChange::Keyword {
                    keyword: taunt,
                    added: true,
                    also: Some(vec![rush]),
                },
                None,
                None,
            ),
            upgrade(
                TuningChange::Number {
                    key: "damage".to_string(),
                    delta: 1,
                },
                Some(2),
                Some(3),
            ),
            upgrade(
                TuningChange::X {
                    key: "Armor".to_string(),
                    delta: 1,
                },
                None,
                None,
            ),
            upgrade(TuningChange::None, None, None),
        ];
        assert_eq!(
            upgrade_lines(Words::new(Locale::En), &upgrades),
            vec![
                "+1 Attack",
                "+2 Attack; +2 Health",
                "Gained Taunt; Gained Rush",
                "Damage 2 → 3",
                "Armor +1",
                "No change",
            ]
        );
        let chinese = upgrade_lines(Words::new(Locale::ZhCn), &upgrades);
        assert_eq!(chinese.len(), upgrades.len(), "one line a Buff");
        assert_eq!(chinese[0], "+1攻击力");
        assert_eq!(
            chinese[3],
            "Damage 2 → 3".replace("Damage", &key_words(Words::new(Locale::ZhCn), "damage"))
        );
        assert_eq!(chinese[5], "无变化");
    }

    #[test]
    fn placeholders_fill_agree_and_mark_what_moved() {
        let def = def("Deal {damage} damage. Draw {draw|card|cards}.");
        let (text, tuned) = filled_text(&def, false, Some(&values(&[("damage", 3), ("draw", 2)])));
        assert_eq!(text, "Deal 3 damage. Draw 2 cards.");
        assert_eq!(
            tuned
                .iter()
                .map(|range| (range.start, range.end, range.key.as_str(), range.way))
                .collect::<Vec<_>>(),
            vec![(5, 6, "damage", Way::Better), (20, 21, "draw", Way::Better),]
        );
        let (printed, none) = filled_text(&def, false, None);
        assert_eq!(printed, "Deal 2 damage. Draw 1 card.");
        assert!(none.is_empty());
    }

    #[test]
    fn a_text_with_no_declared_numbers_is_left_as_written() {
        let mut plain = def("Deal {damage}.");
        plain.params = None;
        assert_eq!(filled_text(&plain, false, None).0, "Deal {damage}.");
    }

    #[test]
    fn a_tuning_is_judged_by_the_direction_that_is_better() {
        let words = Words::new(Locale::En);
        let tuning = Tuning {
            attack: Some(2),
            x: Some(values(&[("Tribute", 1)])),
            ..Tuning::default()
        };
        let got = face_tuning(words, None, false, Some(&tuning), None).expect("a tuning");
        assert_eq!(got.verdict, TuneVerdict::Tuned);
        assert_eq!(got.change_words, vec!["+2 Attack", "Tribute +1"]);
        assert_eq!(got.summary, "Tuned: +2 Attack; Tribute +1");
    }

    #[test]
    fn a_moved_number_reads_printed_to_now() {
        let words = Words::new(Locale::ZhCn);
        let def = def("");
        let got =
            face_tuning(words, Some(&def), false, None, Some(&values(&[("damage", 1)]))).expect("a tuning");
        assert_eq!(got.verdict, TuneVerdict::Degraded);
        assert_eq!(
            got.change_words,
            vec!["Damage 2 → 1".replace("Damage", &words.say("Damage"))]
        );
    }

    #[test]
    fn r1320_each_verdict_has_its_glyph() {
        let glyphs = [TuneVerdict::Upgraded, TuneVerdict::Degraded, TuneVerdict::Tuned].map(verdict_glyph);
        assert_eq!(glyphs, ["▲", "▼", "◆"]);
    }

    /// B3.4: a declared number's key in words, a space before each capital after a small letter or a digit.
    #[test]
    fn a_keys_words_space_each_capital_after_a_small_letter_or_a_digit() {
        let en = Words::new(Locale::En);
        assert_eq!(key_words(en, "drawLimit"), "Draw limit");
        assert_eq!(key_words(en, "maxHP"), "Max hp");
        assert_eq!(key_words(en, "x2Damage"), "X2 damage");
        assert_eq!(key_words(en, "HP"), "Hp");
    }

    /// R386: a Buff on attack moves the attack pip alone; a number set outright that the card declares is no
    /// set change, one it does not declare is; a number printed 0 that the view moved up is better.
    #[test]
    fn r386_the_pips_the_sets_and_a_number_printed_zero() {
        let en = Words::new(Locale::En);
        let tuning =
            |value: serde_json::Value| -> Tuning { serde_json::from_value(value).expect("a tuning") };
        let attack = face_tuning(
            en,
            None,
            false,
            Some(&tuning(serde_json::json!({ "attack": 1 }))),
            None,
        )
        .expect("a tuning");
        assert_eq!((attack.attack, attack.health), (Some(Way::Better), None));
        let card = def("Deal {damage} damage.");
        let declared = tuning(serde_json::json!({ "set": { "damage": 3 } }));
        assert!(face_tuning(en, Some(&card), false, Some(&declared), None).is_none());
        let undeclared = tuning(serde_json::json!({ "set": { "other": 3 } }));
        let set = face_tuning(en, Some(&card), false, Some(&undeclared), None).expect("a tuning");
        assert!(matches!(&set.changes[..], [TuneChange::Set { key, value: 3 }] if key == "other"));
        let mut zero = def("Deal {damage} damage.");
        zero.params.as_mut().expect("its numbers")[0].base = 0;
        let moved =
            face_tuning(en, Some(&zero), false, None, Some(&values(&[("damage", 2)]))).expect("a tuning");
        assert!(matches!(
            &moved.changes[..],
            [TuneChange::Number { way: Way::Better, .. }]
        ));
    }

    #[test]
    fn r386_a_moved_numbers_title_says_which_way() {
        let en = Words::new(Locale::En);
        assert_eq!(tuned_title(en, Way::Better, 2), "Better than printed: 2");
        assert_eq!(tuned_title(en, Way::Worse, 2), "Worse than printed: 2");
    }

    #[test]
    fn a_brace_with_no_key_is_no_placeholder() {
        let found: Vec<(usize, usize, &str)> = placeholders("{1} {a}")
            .iter()
            .map(|one| (one.start, one.end, one.key))
            .collect();
        assert_eq!(found, vec![(4, 7, "a")]);
    }

    /// R386: a moved number's offsets count the words before it, a placeholder the card does not declare kept
    /// whole; one moved below its printed value is worse, one printed 0 moved up is better.
    #[test]
    fn r386_a_moved_numbers_offsets_count_the_words_before_it() {
        let card = def("{other} {draw|card|cards}, then {damage}.");
        let (text, tuned) = filled_text(&card, false, Some(&values(&[("draw", 2), ("damage", 1)])));
        assert_eq!(text, "{other} 2 cards, then 1.");
        let ranges: Vec<(usize, usize, Way)> = tuned
            .iter()
            .map(|range| (range.start, range.end, range.way))
            .collect();
        assert_eq!(ranges, vec![(8, 9, Way::Better), (22, 23, Way::Worse)]);
        let mut zero = def("Deal {damage}.");
        zero.params.as_mut().expect("its numbers")[0].base = 0;
        let (_, tuned) = filled_text(&zero, false, Some(&values(&[("damage", 2)])));
        assert_eq!(
            tuned.iter().map(|range| range.way).collect::<Vec<_>>(),
            vec![Way::Better]
        );
    }

    #[test]
    fn r8393000_a_marked_number_adds_the_spell_damage_the_view_gives() {
        let mut card = def("Deal {damage} damage. Draw {draw|card|cards}.");
        card.spell_damage = Some(vec!["damage".to_string()]);
        let (text, tuned) = filled_face_text(&card, false, None, Some(2));
        assert_eq!(text, "Deal 4 damage. Draw 1 card.");
        assert_eq!(
            tuned,
            vec![TunedRange {
                start: 5,
                end: 6,
                key: "damage".to_string(),
                printed: 2,
                way: Way::Better,
                spell_damage: Some(2),
            }]
        );
        assert_eq!(
            filled_face_text(&card, false, None, None).0,
            "Deal 2 damage. Draw 1 card."
        );
        let mut unmarked = card.clone();
        unmarked.spell_damage = None;
        let (text, tuned) = filled_face_text(&unmarked, false, None, Some(2));
        assert_eq!(text, "Deal 2 damage. Draw 1 card.");
        assert!(tuned.is_empty());
    }

    #[test]
    fn r8393000_a_tuned_and_raised_number_shows_the_sum() {
        let mut card = def("Deal {damage} damage.");
        card.radiant.text = card.base.text.clone();
        card.spell_damage = Some(vec!["damage".to_string()]);
        let (text, tuned) = filled_face_text(&card, false, Some(&values(&[("damage", 3)])), Some(2));
        assert_eq!(text, "Deal 5 damage.");
        assert_eq!(tuned[0].printed, 2);
        assert_eq!(tuned[0].spell_damage, Some(2));
        assert_eq!(tuned[0].way, Way::Better);
        let (text, tuned) = filled_face_text(&card, true, Some(&values(&[("damage", 2)])), Some(2));
        assert_eq!(text, "Deal 4 damage.");
        assert_eq!(
            (tuned[0].printed, tuned[0].way, tuned[0].spell_damage),
            (4, Way::Better, Some(2))
        );
    }

    #[test]
    fn r8393000_a_raised_numbers_title_names_its_spell_damage() {
        let en = Words::new(Locale::En);
        assert_eq!(number_title(en, Way::Better, 2, 4, Some(2)), "+2 Spell Damage");
        assert_eq!(
            number_title(en, Way::Better, 2, 5, Some(2)),
            "Better than printed: 2 · +2 Spell Damage"
        );
        assert_eq!(
            number_title(en, Way::Better, 4, 4, Some(2)),
            "Worse than printed: 4 · +2 Spell Damage"
        );
        assert_eq!(
            number_title(en, Way::Better, 2, 3, None),
            "Better than printed: 2"
        );
        // Better lower (a hit on its own hero).
        assert_eq!(
            number_title(en, Way::Worse, 2, 5, Some(2)),
            "Worse than printed: 2 · +2 Spell Damage"
        );
        assert_eq!(
            number_title(en, Way::Worse, 3, 3, Some(2)),
            "Better than printed: 3 · +2 Spell Damage"
        );
    }
}
