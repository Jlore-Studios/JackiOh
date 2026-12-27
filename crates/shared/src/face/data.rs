//! The face model's data as the build script compiled it in (`build.rs`): immutable tables.

/// SPEC §6.
pub struct GlossaryRow {
    pub id: &'static str,
    pub label: &'static str,
    pub rule: &'static str,
    pub section: &'static str,
    pub row: Option<&'static str>,
    pub aliases: &'static [&'static str],
    /// R5722000: false for a term that prints bold and has no tooltip or glossary line.
    pub tip: bool,
}

/// §8 #98, R752.
pub struct PowerRow {
    pub name: &'static str,
    pub x: i32,
    pub title: &'static str,
    pub radiant_title: &'static str,
    pub base: &'static str,
    pub radiant: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortForm {
    Lines(usize),
    Colon,
    Clamp,
    /// Words written for the face in play and in a hand (issue #3941, R3941001): its in-game text, `{key}`s
    /// filled. `zh` is its Chinese; a Chinese face without one clamps.
    Written {
        en: &'static str,
        zh: Option<&'static str>,
        /// R9650000: the short names the words, English or Chinese, give cards, with the card each stands for.
        names: ShortNames,
    },
}

/// R9650000: `(name, card id)` rows, sorted by name.
pub type ShortNames = &'static [(&'static str, &'static str)];

/// ME-CN, R1303.
pub struct ChineseRow {
    pub name: &'static str,
    pub base: &'static str,
    pub radiant: &'static str,
    pub previews: &'static [(&'static str, &'static str)],
}

pub type ShortPair = (Option<ShortForm>, Option<ShortForm>);

/// R5693000: a card's long description on one face, its rules in whole sentences (`long.rs`), `{key}`s and all.
/// `zh` is the face's own in Simplified Chinese; a Chinese face without one has no long description.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LongWords {
    pub en: &'static str,
    pub zh: Option<&'static str>,
}

/// R5693000: a card's long descriptions: its base face's, then its Radiant face's where its words differ.
pub type LongPair = (LongWords, Option<LongWords>);

include!(concat!(env!("OUT_DIR"), "/face_data.rs"));

pub fn find<'a, T>(table: &'a [(&'static str, T)], key: &str) -> Option<&'a T> {
    table
        .binary_search_by(|(candidate, _)| (*candidate).cmp(key))
        .ok()
        .map(|at| &table[at].1)
}
