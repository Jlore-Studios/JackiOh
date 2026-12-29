//! A card's words in Simplified Chinese (ME-CN, R1300–R1303): the two sidecars beside the catalog
//! (`crates/cards/chinese.json` and `chinese-terms.json`, compiled in by `build.rs`). Presentation only
//! (CLAUDE.md rule 7): no rule reads them.
//!
//! The first table is keyed by catalog id: each card's and token's name and both faces' texts, each text with
//! exactly the `{key}`s its English face has (an English `{key|singular|plural}` is a plain `{key}` there, a
//! measure word beside it), and its preview labels. The second holds the frame's words.
//!
//! A card is drawn in Chinese where the view says it is (`CardView.chinese`, R1301), whatever the reader's
//! language, and for a reader who reads Chinese (R711000) every card is drawn from these tables.

use jackioh_engine::catalog::{identity_of, past_card_of, past_version_of, versioned_name};
use jackioh_engine::config::{FUSED_NAME_PREFIX, GLITCH_DEF_ID};
use jackioh_engine::wire::{CardDef, CardType, Keyword, KeywordKind, Tag};

use super::data::{
    CHINESE_ALL_TRIBES, CHINESE_CARDS, CHINESE_GLOSSARY, CHINESE_KEYWORDS, CHINESE_RADIANT, CHINESE_TAGS,
    CHINESE_TYPES, ChineseRow, find,
};
use super::fused::{FUSED_LINE, is_fused};
use super::glitch::glitch_words;
use super::language::Tongue;
use super::tuning::fill_params_text;
use super::words::Words;

pub const CHINESE_COMMA: &str = "，";

/// R9157001: "融合", what stands before the word a Fused token's ingredients share, as `FUSED_NAME_PREFIX`
/// does in English.
const CHINESE_FUSED_PREFIX: &str = "融合";

/// Glitch (issue #170, SPEC §7) wears corrupted words wherever a lookup answers for it (`glitch.rs`).
pub fn is_glitch(def_id: &str) -> bool {
    def_id == GLITCH_DEF_ID
}

pub fn type_word(type_: CardType) -> &'static str {
    find(CHINESE_TYPES, type_.as_str())
        .copied()
        .unwrap_or(type_.as_str())
}

pub fn tag_word(tag: Tag) -> &'static str {
    find(CHINESE_TAGS, tag.as_str()).copied().unwrap_or(tag.as_str())
}

pub fn keyword_kind_word(kind: KeywordKind) -> &'static str {
    find(CHINESE_KEYWORDS, kind.as_str())
        .copied()
        .unwrap_or(kind.as_str())
}

pub fn all_tribes_word() -> &'static str {
    CHINESE_ALL_TRIBES
}

pub fn radiant_word() -> &'static str {
    CHINESE_RADIANT
}

fn entry_of(def_id: &str) -> Option<&'static ChineseRow> {
    find(CHINESE_CARDS, def_id)
}

/// R1301, R5049000: a face's Chinese template; `None` for a card with no entry, and Glitch.
pub(crate) fn chinese_template(def_id: &str, radiant: bool) -> Option<&'static str> {
    if is_glitch(def_id) {
        return None;
    }
    entry_of(def_id).map(|entry| if radiant { entry.radiant } else { entry.base })
}

fn ingredient_entries(def: &CardDef) -> Option<Vec<(&'static ChineseRow, bool)>> {
    let ingredients = def.ingredients.as_ref().filter(|list| !list.is_empty())?;
    ingredients
        .iter()
        .map(|ingredient| entry_of(&ingredient.def_id).map(|entry| (entry, ingredient.radiant == Some(true))))
        .collect()
}

/// What a definition with no entry of its own is named for: the card a past version is of (R9534000) or a
/// fused one still is (R9157000), else the tag or type a Fused token's cards share (R9157001). `None` for any
/// other definition.
pub(crate) enum BorrowedNaming<'d> {
    Card(&'d str),
    Tag(Tag),
    Type(CardType),
}

pub(crate) fn borrowed_naming(def: &CardDef) -> Option<BorrowedNaming<'_>> {
    let kept = past_card_of(identity_of(&def.id));
    if entry_of(kept).is_some() {
        return Some(BorrowedNaming::Card(kept));
    }
    if !is_fused(&def.id) {
        return None;
    }
    let of = def.name.strip_prefix(FUSED_NAME_PREFIX)?;
    match (of.parse::<Tag>(), of.parse::<CardType>()) {
        (Ok(tag), _) => Some(BorrowedNaming::Tag(tag)),
        (_, Ok(type_)) => Some(BorrowedNaming::Type(type_)),
        _ => None,
    }
}

/// Its Chinese name: its card's, else 融合 and the shared tag's or type's word.
fn borrowed_name_of(def: &CardDef) -> Option<String> {
    let word = match borrowed_naming(def)? {
        BorrowedNaming::Card(id) => return entry_of(id).map(|kept| kept.name.to_string()),
        BorrowedNaming::Tag(tag) => tag_word(tag),
        BorrowedNaming::Type(type_) => type_word(type_),
    };
    Some(format!("{CHINESE_FUSED_PREFIX}{word}"))
}

/// R1301: `def` with its name and both faces' texts in Chinese. A fused one's (R468) are its ingredients'
/// joined as the engine joins the English (R469: one fused on its Radiant face puts that face in the base
/// text too), its name `borrowed_name_of`. Any other with no entry, and Glitch, comes back as given.
pub fn chinese_def(def: &CardDef) -> CardDef {
    if is_glitch(&def.id) {
        return def.clone();
    }
    let mut out = def.clone();
    if let Some(own) = entry_of(&def.id) {
        out.name = own.name.to_string();
        out.base.text = own.base.to_string();
        out.radiant.text = own.radiant.to_string();
        return out;
    }
    if let Some(name) = borrowed_name_of(def) {
        out.name = name;
    }
    let Some(parts) = ingredient_entries(def) else {
        return out;
    };
    out.base.text = parts
        .iter()
        .map(|(entry, radiant)| if *radiant { entry.radiant } else { entry.base })
        .collect::<Vec<_>>()
        .join(FUSED_LINE);
    out.radiant.text = parts
        .iter()
        .map(|(entry, _)| entry.radiant)
        .collect::<Vec<_>>()
        .join(FUSED_LINE);
    out
}

pub fn chinese_keyword(keyword: &Keyword) -> String {
    let word = keyword_kind_word(keyword.kind());
    match keyword.n() {
        Some(n) => format!("{word}{n}"),
        None => word.to_string(),
    }
}

pub(crate) fn chinese_previews(def_id: &str) -> &'static [(&'static str, &'static str)] {
    entry_of(def_id).map_or(&[], |entry| entry.previews)
}

/// R280, R1301: a preview label in the text's words: of the card's templates (its own or its ingredients'), filled as
/// its face is, the one whose English fill is `label` gives its own template, filled the same way; a
/// label no template fills comes back as it is.
pub fn preview_label(
    tongue: Tongue<'_>,
    def: &CardDef,
    radiant: bool,
    label: &str,
    values: Option<&indexmap::IndexMap<String, i32>>,
) -> String {
    let fill = |template: &str| fill_params_text(def, template, radiant, values);
    let ids = std::iter::once(def.id.as_str()).chain(
        def.ingredients
            .iter()
            .flatten()
            .map(|ingredient| ingredient.def_id.as_str()),
    );
    for id in ids {
        for (english, own) in tongue.previews(id) {
            if fill(english) == label {
                return fill(own);
            }
        }
    }
    label.to_string()
}

/// Whether `text` is a keyword or a glossary term the reader's language has a word for.
pub fn is_reader_keyword(words: Words, text: &str) -> bool {
    match words.tongue(false) {
        Tongue::English => false,
        Tongue::Chinese => find(CHINESE_KEYWORDS, text).is_some() || find(CHINESE_GLOSSARY, text).is_some(),
        Tongue::Other(own) => [&own.terms.keywords, &own.terms.glossary]
            .iter()
            .any(|table| table.get(text).is_some_and(|word| !word.is_empty())),
    }
}

/// R711000: a keyword or glossary term in a tuning change's English ("Armor 2") as the reader reads it
/// ("护甲2"); as given when the reader's language has no table.
pub fn reader_keyword(words: Words, text: &str) -> String {
    let candidates: Vec<(&str, &str)> = match words.tongue(false) {
        Tongue::English => return text.to_string(),
        Tongue::Chinese => CHINESE_GLOSSARY
            .iter()
            .map(|(id, (label, _))| (*id, *label))
            .filter(|(id, _)| find(CHINESE_KEYWORDS, id).is_none())
            .chain(CHINESE_KEYWORDS.iter().map(|(id, word)| (*id, *word)))
            .collect(),
        Tongue::Other(own) => own
            .terms
            .glossary
            .iter()
            .filter(|(id, _)| !own.terms.keywords.contains_key(*id))
            .chain(&own.terms.keywords)
            .filter(|(_, word)| !word.is_empty())
            .map(|(id, word)| (id.as_str(), word.as_str()))
            .collect(),
    };
    let space = if words.language.is_some() { " " } else { "" };
    let mut best: Option<(&str, &str)> = None;
    for (id, word) in candidates {
        let named = text == id || text.strip_prefix(id).is_some_and(|rest| rest.starts_with(' '));
        if named && best.is_none_or(|(known, _)| id.chars().count() > known.chars().count()) {
            best = Some((id, word));
        }
    }
    match best {
        Some((id, word)) => match text[id.len()..].trim() {
            "" => word.to_string(),
            rest => format!("{word}{space}{rest}"),
        },
        None => text.to_string(),
    }
}

pub fn list_separator(words: Words<'_>) -> &str {
    match words.tongue(false) {
        Tongue::Chinese => "；",
        Tongue::Other(own) => own.terms.separator.as_deref().unwrap_or("; "),
        Tongue::English => "; ",
    }
}

/// R1301: the Chinese name of the card `def_id` names: its entry's, or a past or fused card's
/// (`borrowed_name_of`); else `english`, as given.
pub fn chinese_name(def_id: &str, english: &str, def: Option<&CardDef>) -> String {
    if is_glitch(def_id) {
        return english.to_string();
    }
    if let Some(own) = entry_of(def_id) {
        return own.name.to_string();
    }
    def.and_then(borrowed_name_of)
        .unwrap_or_else(|| english.to_string())
}

/// A card's printed name, else its def id; Glitch's, corrupted (`glitch.rs`).
pub fn english_name(def_id: &str, def: Option<&CardDef>) -> String {
    if is_glitch(def_id) {
        return glitch_words().name;
    }
    def.map_or_else(|| def_id.to_string(), |def| def.name.clone())
}

/// `english_name` in `tongue`'s words (R1301, R711000), a past version's with its version (R9534000).
pub fn shown_name(def_id: &str, def: Option<&CardDef>, tongue: Tongue<'_>) -> String {
    let name = tongue.name(def_id, &english_name(def_id, def), def);
    match past_version_of(def_id).filter(|_| def.is_some()) {
        Some(version) => versioned_name(&name, version),
        None => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::face::types::Locale;

    #[test]
    fn a_keyword_sticks_its_number_to_its_word() {
        assert_eq!(chinese_keyword(&Keyword::Armor { n: 7 }), "护甲7");
        assert_eq!(chinese_keyword(&Keyword::Taunt), "嘲讽");
    }

    #[test]
    fn a_reader_of_chinese_reads_a_keyword_in_a_change_in_chinese() {
        let zh = Words::new(Locale::ZhCn);
        assert_eq!(reader_keyword(zh, "Armor 2"), "护甲2");
        assert_eq!(reader_keyword(zh, "Taunt"), "嘲讽");
        assert_eq!(reader_keyword(zh, "Nothing"), "Nothing");
        assert_eq!(reader_keyword(Words::new(Locale::En), "Armor 2"), "Armor 2");
    }

    #[test]
    fn only_glitch_is_glitch() {
        assert!(is_glitch(GLITCH_DEF_ID));
        assert!(!is_glitch("core-008"));
    }

    /// R1303, R1382: the frame's words from the terms table: a tag's, the five tribes' and the Radiant
    /// reference's.
    #[test]
    fn r1303_the_frames_words_are_the_terms_tables() {
        assert_eq!(tag_word(Tag::Human), "人类");
        assert_eq!(all_tribes_word(), "全部种族");
        assert_eq!(radiant_word(), "光辉");
    }

    /// R280, R1301: a preview label a card's template fills in English comes back as that template's Chinese.
    #[test]
    fn r1301_a_preview_label_reads_as_its_templates_chinese() {
        jackioh_cards::register_all();
        let def = jackioh_cards::CATALOG.get("core-022").expect("core-022");
        assert_eq!(
            preview_label(Tongue::Chinese, def, false, "remember it", None),
            "记住它"
        );
        assert_eq!(
            preview_label(Tongue::Chinese, def, false, "no such label", None),
            "no such label"
        );
    }

    /// R711000: a text naming two terms, one the start of the other, reads as the longer.
    #[test]
    fn r711000_a_text_reads_as_the_longest_term_it_names() {
        let zh = Words::new(Locale::ZhCn);
        assert_eq!(reader_keyword(zh, "Animated on your turn"), "你的回合活化");
        assert_eq!(reader_keyword(zh, "Starship Piece 2"), "星舰部件2");
    }

    #[test]
    fn r1301_a_card_with_no_entry_keeps_the_english_name_given() {
        jackioh_cards::register_all();
        let mut def = jackioh_cards::CATALOG.get("core-008").expect("core-008").clone();
        def.id = "no-such-card".to_string();
        def.ingredients = None;
        assert_eq!(chinese_name("no-such-card", "Given", Some(&def)), "Given");
    }
}
