//! Where a card's text names another card (SPEC §10.10, R279). The catalog lists the cards and tokens a
//! text names (`CardDef.refs`); `crates/cards/tests/cross/references.rs` proves the list with one naming
//! rule, which this module reads the same way. Presentation only (CLAUDE.md rule 7); shown faces are
//! printed catalog faces, public by §5.1.

use jackioh_engine::wire::CardDef;

use super::data::ShortNames;
use super::text::find_from;

/// A name in a text that points at a card: [start, end) in characters, the card's id, and whether Radiant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefMatch {
    pub start: usize,
    pub end: usize,
    pub id: String,
    pub radiant: bool,
}

const PLURAL: char = 's';
/// R9602000: what each word of a name may end in where a text of another language writes it in the plural
/// ("Fichas de Oveja", "Cascarones"), the longer first.
const PLURALS: [&str; 2] = ["es", "s"];
pub const RADIANT_WORD: &str = "Radiant ";

/// R903: "Coin" names The Coin (M #27's texts use the short name), and so does Italian's "Moneta" (R10607000).
fn aliases_of(name: &str) -> &'static [&'static str] {
    match name {
        "The Coin" => &["Coin"],
        "La Moneta" => &["Moneta"],
        _ => &[],
    }
}

/// Rules phrases that hold a card's name without naming it (R961): "Jade Counter" holds "Jade" (Meditative
/// #39.2); "Fortify Mind" (M #22.1) holds "Fortify" (Training Grounds #12) and still names itself (R2198004).
const RULES_PHRASES: [&str; 2] = ["Jade Counter", "Fortify Mind"];

/// How a text names a card and its Radiant face (R279).
#[derive(Clone, Copy, Debug)]
pub struct RefStyle<'a> {
    /// What stands right before a name, or right after it, that points at the Radiant face.
    pub before: &'a str,
    pub after: &'a str,
    /// R9596000: whether a name may take an ending ("Kedi'yi", "카드를"), so only its start needs an edge. Its
    /// words may stand in the plural too (R9602000).
    pub suffixed: bool,
    /// R10607000: whether a plural changes the word's last letters ("Pedina", "Pedine"), as Italian's does.
    pub italian: bool,
}

impl<'a> RefStyle<'a> {
    pub fn exact(before: &'a str) -> RefStyle<'a> {
        RefStyle {
            before,
            after: "",
            suffixed: false,
            italian: false,
        }
    }
}

/// The last Latin letter before the scripts that write no space between words, less the Vietnamese block.
const LATIN_END: char = '\u{024F}';
const VIETNAMESE: std::ops::RangeInclusive<char> = '\u{1E00}'..='\u{1EFF}';

pub(super) fn is_latin(c: Option<&char>) -> bool {
    c.is_some_and(|c| c.is_alphanumeric() && (*c <= LATIN_END || VIETNAMESE.contains(c)))
}

fn is_word_char(c: Option<&char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphanumeric() || *c == '\'' || *c == '-')
}

fn bare_name(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let Some(last) = chars.iter().rposition(|c| !c.is_whitespace()) else {
        return name.to_string();
    };
    if !matches!(chars[last], ')' | '）') {
        return name.to_string();
    }
    let Some(open) =
        (0..last).find(|at| matches!(chars[*at], '(' | '（') && !chars[*at..last].contains(&'\n'))
    else {
        return name.to_string();
    };
    let mut from = open;
    while from > 0 && chars[from - 1].is_whitespace() {
        from -= 1;
    }
    chars[..from].iter().collect()
}

pub fn names_of(def: &CardDef) -> Vec<String> {
    let bare = bare_name(&def.name);
    let mut out = if bare == def.name {
        vec![def.name.clone()]
    } else {
        vec![def.name.clone(), bare]
    };
    out.extend(aliases_of(&def.name).iter().map(|alias| (*alias).to_string()));
    out
}

/// Whether the match at [start, end) lies inside a rules phrase (the whole phrase is not, R2198004).
fn inside_rules_phrase(text: &[char], start: usize, end: usize) -> bool {
    RULES_PHRASES.iter().any(|phrase| {
        let phrase: Vec<char> = phrase.chars().collect();
        let mut from = 0;
        while let Some(at) = find_from(text, &phrase, from) {
            if at <= start && end <= at + phrase.len() && !(at == start && end == at + phrase.len()) {
                return true;
            }
            from = at + 1;
        }
        false
    })
}

/// A vowel without its written stress, which a plural may drop ("Cascarón", "Cascarones").
fn unstressed(c: char) -> char {
    match c {
        'á' => 'a',
        'é' => 'e',
        'í' => 'i',
        'ó' => 'o',
        'ú' => 'u',
        other => other,
    }
}

/// R10607000: the ends an Italian word may have in the singular and the one each takes in the plural, the longer
/// first ("Roccia", "Rocce"; "Maledizione", "Maledizioni"; "Antica", "Antiche").
const ITALIAN_PLURALS: [(&str, &str); 12] = [
    ("cia", "ce"),
    ("gia", "ge"),
    ("io", "i"),
    ("ca", "che"),
    ("ga", "ghe"),
    ("co", "chi"),
    ("go", "ghi"),
    ("co", "ci"),
    ("a", "e"),
    ("a", "i"),
    ("o", "i"),
    ("e", "i"),
];

/// Where `word` ends if it stands at `at` in an Italian plural.
fn italian_plural_end(text: &[char], word: &[char], at: usize) -> Option<usize> {
    ITALIAN_PLURALS.iter().find_map(|(one, many)| {
        let one: Vec<char> = one.chars().collect();
        let mut written = word.strip_suffix(one.as_slice())?.to_vec();
        written.extend(many.chars());
        let end = at + written.len();
        (text.get(at..end) == Some(written.as_slice()) && !is_latin(text.get(end))).then_some(end)
    })
}

/// R9602000: where `name` ends if it stands at `at` with any of its words in the plural. A word in it that
/// takes no plural ending is written as the name writes it.
fn plural_end(text: &[char], name: &[char], at: usize, italian: bool) -> Option<usize> {
    let mut end = at;
    for (index, word) in name.split(|c| *c == ' ').enumerate() {
        if index > 0 {
            if text.get(end) != Some(&' ') {
                return None;
            }
            end += 1;
        }
        if italian && let Some(stop) = italian_plural_end(text, word, end) {
            end = stop;
            continue;
        }
        let after = end + word.len();
        let written = text.get(end..after)?;
        let plural = PLURALS.iter().map(|ending| ending.chars()).find(|ending| {
            let stop = after + ending.clone().count();
            let tail = text.get(after..stop);
            tail.is_some_and(|tail| tail.iter().copied().eq(ending.clone())) && !is_latin(text.get(stop))
        });
        let same = match plural {
            Some(_) => written
                .iter()
                .map(|c| unstressed(*c))
                .eq(word.iter().map(|c| unstressed(*c))),
            None => written == word,
        };
        if !same {
            return None;
        }
        end = after + plural.map_or(0, Iterator::count);
    }
    (!name.is_empty() && !is_latin(text.get(end))).then_some(end)
}

fn occurrences(text: &[char], name: &[char], style: RefStyle<'_>) -> Vec<(usize, usize)> {
    let RefStyle {
        suffixed, italian, ..
    } = style;
    let mut found = Vec::new();
    if suffixed {
        for at in 0..text.len() {
            if !(at > 0 && is_latin(text.get(at - 1)))
                && let Some(end) = plural_end(text, name, at, italian)
                && !inside_rules_phrase(text, at, end)
            {
                found.push((at, end));
            }
        }
    }
    let mut from = 0;
    while let Some(at) = find_from(text, name, from) {
        let mut end = at + name.len();
        let whole = if suffixed {
            !(at > 0 && is_latin(text.get(at - 1)) && is_latin(name.first()))
        } else {
            if text.get(end) == Some(&PLURAL) {
                end += 1;
            }
            !(at > 0 && is_word_char(text.get(at - 1))) && !is_word_char(text.get(end))
        };
        if whole && !inside_rules_phrase(text, at, end) {
            found.push((at, end));
        }
        from = at + 1;
    }
    found
}

/// What a face's written words say of the cards they name (R3941001, R9650000).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shortened {
    /// The short names the words give cards, with the card each stands for.
    pub names: ShortNames,
    /// The cards the whole text first names Radiant: the words name their Radiant faces, said or not.
    pub radiant: Vec<String>,
}

impl Shortened {
    /// `whole` is what the face's whole text names, in order.
    pub fn new(names: ShortNames, whole: &[RefMatch]) -> Shortened {
        let radiant = whole
            .iter()
            .enumerate()
            .filter(|(at, found)| found.radiant && whole[..*at].iter().all(|before| before.id != found.id))
            .map(|(_, found)| found.id.clone())
            .collect();
        Shortened { names, radiant }
    }
}

/// The names in `text` that point at one of `refs`, in order, never overlapping: of two starting together
/// the longer wins; one inside another is none. `style` says what marks a name pointing at the Radiant face
/// (a Chinese text, R1301, writes "光辉" right before it).
pub fn find_refs(text: &[char], refs: &[CardDef], style: RefStyle<'_>) -> Vec<RefMatch> {
    find_named(text, refs, &Shortened::default(), style)
}

/// `find_refs` over written words, which may name a card in short (R9650000).
pub fn find_named(
    text: &[char],
    refs: &[CardDef],
    shortened: &Shortened,
    style: RefStyle<'_>,
) -> Vec<RefMatch> {
    let before: Vec<char> = style.before.chars().collect();
    let after: Vec<char> = style.after.chars().collect();
    let mut candidates: Vec<RefMatch> = Vec::new();
    for def in refs {
        let short = shortened
            .names
            .iter()
            .filter(|(_, id)| *id == def.id)
            .map(|(name, _)| (*name).to_string());
        let always_radiant = shortened.radiant.contains(&def.id);
        for name in names_of(def).into_iter().chain(short) {
            let name: Vec<char> = name.chars().collect();
            for (start, end) in occurrences(text, &name, style) {
                let from = start.saturating_sub(before.len());
                let marked = text[end..].starts_with(&after)
                    || (style.italian && plural_end(text, &after, end, true).is_some());
                candidates.push(RefMatch {
                    start,
                    end,
                    id: def.id.clone(),
                    radiant: always_radiant || (text[from..start] == before[..] && marked),
                });
            }
        }
    }
    candidates.sort_by(|a, b| a.start.cmp(&b.start).then(b.end.cmp(&a.end)));
    let mut kept: Vec<RefMatch> = Vec::new();
    let mut reach = 0;
    let mut reached = false;
    for candidate in candidates {
        if reached && candidate.start < reach {
            continue;
        }
        reach = candidate.end;
        reached = true;
        kept.push(candidate);
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(id: &str, name: &str) -> CardDef {
        serde_json::from_value(serde_json::json!({
            "id": id, "index": "1", "name": name, "set": "Core", "type": "Unit", "tags": [], "rarity": "Common", "token": false,
            "cost": 1, "base": { "keywords": [], "text": "" }, "radiant": { "keywords": [], "text": "" }
        }))
        .expect("a definition")
    }

    fn found(text: &str, refs: &[CardDef]) -> Vec<(usize, usize, String, bool)> {
        let text: Vec<char> = text.chars().collect();
        find_refs(&text, refs, RefStyle::exact(RADIANT_WORD))
            .into_iter()
            .map(|m| (m.start, m.end, m.id, m.radiant))
            .collect()
    }

    #[test]
    fn a_name_links_alone_or_plural_and_never_inside_a_word() {
        let ghoul = def("t-1", "Ghoul Token");
        assert_eq!(
            found("Summon a Ghoul Token.", std::slice::from_ref(&ghoul)),
            vec![(9, 20, "t-1".to_string(), false)]
        );
        assert_eq!(
            found("Summon two Ghoul Tokens.", std::slice::from_ref(&ghoul)),
            vec![(11, 23, "t-1".to_string(), false)]
        );
        assert!(found("Summon a XGhoul Token.", &[ghoul]).is_empty());
    }

    #[test]
    fn a_radiant_word_before_a_name_points_at_the_radiant_face() {
        let ghoul = def("t-1", "Ghoul Token");
        assert_eq!(
            found("Summon a Radiant Ghoul Token.", &[ghoul]),
            vec![(17, 28, "t-1".to_string(), true)]
        );
    }

    #[test]
    fn the_longer_name_wins_where_two_start_together() {
        let rush = def("t-2", "Rush");
        let token = def("t-3", "Rush Token");
        assert_eq!(
            found("A Rush Token.", &[rush, token]),
            vec![(2, 12, "t-3".to_string(), false)]
        );
    }

    #[test]
    fn a_name_before_a_parenthesis_is_a_name_too() {
        assert_eq!(
            names_of(&def("t-4", "Call to Chaos (Edition)")),
            vec!["Call to Chaos (Edition)", "Call to Chaos"]
        );
        assert_eq!(names_of(&def("t-5", "The Coin")), vec!["The Coin", "Coin"]);
    }

    /// R961, R2198004: a name inside a rules phrase names nothing, a name that is the whole phrase names its
    /// card, a name outside still names its own.
    #[test]
    fn r961_a_name_inside_a_rules_phrase_names_nothing_and_the_whole_phrase_itself() {
        let jade = def("m-39", "Jade");
        let fortify = def("tg-12", "Fortify");
        let mind = def("m-22", "Fortify Mind");
        assert!(found("Gain a Jade Counter.", std::slice::from_ref(&jade)).is_empty());
        assert!(found("Jade Counter: gain one.", std::slice::from_ref(&jade)).is_empty());
        assert_eq!(
            found("A Jade Counter, then Jade.", &[jade]),
            vec![(21, 25, "m-39".to_string(), false)]
        );
        assert!(found("Cast Fortify Mind.", std::slice::from_ref(&fortify)).is_empty());
        assert_eq!(
            found("Fortify Mind: draw a card.", std::slice::from_ref(&mind)),
            vec![(0, 12, "m-22".to_string(), false)]
        );
        assert_eq!(
            found("Fortify, then Fortify Mind.", &[fortify, mind]),
            vec![
                (0, 7, "tg-12".to_string(), false),
                (14, 26, "m-22".to_string(), false)
            ]
        );
    }

    /// R279: a name at the text's start, two apart and two touching are each a name; a hyphen joins a word.
    #[test]
    fn r279_names_at_the_start_apart_or_touching_are_names_and_a_hyphen_joins_a_word() {
        let ghoul = def("t-1", "Ghoul Token");
        assert_eq!(
            found("Ghoul Token arrives.", std::slice::from_ref(&ghoul)),
            vec![(0, 11, "t-1".to_string(), false)]
        );
        assert!(found("An Anti-Ghoul Token.", &[ghoul]).is_empty());
        assert_eq!(
            found(
                "Rush, then a Rush Token.",
                &[def("t-2", "Rush"), def("t-3", "Rush Token")]
            ),
            vec![
                (0, 4, "t-2".to_string(), false),
                (13, 23, "t-3".to_string(), false)
            ]
        );
        assert_eq!(
            found("Bang!!Pow", &[def("a", "Bang!"), def("b", "!Pow")]),
            vec![(0, 5, "a".to_string(), false), (5, 9, "b".to_string(), false)]
        );
    }

    #[test]
    fn a_name_that_is_all_parenthesis_has_no_bare_name() {
        assert_eq!(bare_name("(Edition)"), "");
    }

    /// R9596000: an ending may follow a name in another language, and a longer word never holds one.
    #[test]
    fn r9596000_a_name_is_found_before_a_suffix_and_not_inside_a_word() {
        let named = |name: &str, text: &str| {
            let mut def = jackioh_cards::CATALOG["core-001"].clone();
            def.name = name.to_string();
            let style = RefStyle {
                before: "",
                after: " brila",
                suffixed: true,
                italian: false,
            };
            let text: Vec<char> = text.chars().collect();
            let found = find_refs(&text, &[def], style);
            found.first().map(|found| (found.start, found.radiant))
        };
        assert_eq!(named("Kedi", "Bir Kedi'yi al"), Some((4, false)));
        assert_eq!(named("카드", "이카드를 뽑는다"), Some((1, false)));
        assert_eq!(named("Kedi", "éKedi"), None);
        assert_eq!(named("Kedi", "Al Kedi brila"), Some((3, true)));
    }

    /// R10607000: an Italian plural changes the end of a name's words, and of the Radiant word after it.
    #[test]
    fn r10607000_an_italian_name_is_found_in_the_plural() {
        let named = |name: &str, text: &str, italian: bool| {
            let style = RefStyle {
                before: "",
                after: " Radiante",
                suffixed: true,
                italian,
            };
            let text: Vec<char> = text.chars().collect();
            let found = find_refs(&text, &[def("t-1", name)], style);
            found
                .first()
                .map(|m| (text[m.start..m.end].iter().collect::<String>(), m.radiant))
        };
        let says = |name: &str, radiant: bool| Some((name.to_string(), radiant));
        for (one, many) in [
            ("Pedina Assalto", "Pedine Assalto"),
            ("Roccia Propizia", "Rocce Propizie"),
            ("Maledizione Antica", "Maledizioni Antiche"),
            ("Libro di Nerf", "Libri di Nerf"),
            ("Torcia", "Torce"),
            ("Drago", "Draghi"),
            ("Arco", "Archi"),
            ("Portale Onirico", "Portali Onirici"),
            ("Virus di Yile", "Virus di Yile"),
            ("Fantasma", "Fantasmi"),
            ("La Moneta", "Monete"),
        ] {
            let text = format!("Aggiungi 2 {many} alla tua mano.");
            assert_eq!(named(one, &text, true), says(many, false));
            let text = format!("Aggiungi 2 {many} Radianti alla tua mano.");
            assert_eq!(named(one, &text, true), says(many, true));
            let text = format!("Aggiungi 1 {one} Radiante alla tua mano.");
            assert_eq!(named(one, &text, true), says(one, true));
        }
        assert_eq!(named("Pedina", "le Pedinette", true), None);
        assert_eq!(named("Pedina", "2 Pedine", false), None, "Italian alone");
    }

    /// R9602000: each word of a name may take its plural in another language, and the Radiant word after it too.
    #[test]
    fn r9602000_a_name_is_found_with_its_words_in_the_plural() {
        let named = |name: &str, text: &str| {
            let style = RefStyle {
                before: "",
                after: " Radiante",
                suffixed: true,
                italian: false,
            };
            let text: Vec<char> = text.chars().collect();
            let found = find_refs(&text, &[def("t-1", name)], style);
            found
                .first()
                .map(|m| (text[m.start..m.end].iter().collect::<String>(), m.radiant))
        };
        let says = |name: &str, radiant: bool| Some((name.to_string(), radiant));
        assert_eq!(
            named("Ficha de Oveja", "Invoca dos Fichas de Oveja."),
            says("Fichas de Oveja", false)
        );
        assert_eq!(
            named("Ficha de Oveja", "Dos Fichas de Oveja Radiantes."),
            says("Fichas de Oveja", true)
        );
        assert_eq!(named("Cascarón", "en Cascarones"), says("Cascarones", false));
        assert_eq!(
            named("Esbirro capitán", "Tus Esbirros capitanes"),
            says("Esbirros capitanes", false)
        );
        assert_eq!(
            named("Defensor de la casa correcta", "Defensores de la casa correcta"),
            says("Defensores de la casa correcta", false)
        );
        assert_eq!(named("Ficha de Oveja", "Fichas  de Oveja"), None, "two spaces");
        assert_eq!(named("Ficha de Oveja", "SFichas de Oveja"), None, "inside a word");
        assert_eq!(named("Ficha de Oveja", "Fichero de Oveja"), None, "another word");
        assert_eq!(named("Cascarón", "Cascaronte"), None, "a longer word");
        assert_eq!(
            named("Cascarón", "Cascaron"),
            None,
            "the stress is lost with no plural"
        );
        assert!(
            found("Summon Fichas de Oveja.", &[def("t-1", "Ficha de Oveja")]).is_empty(),
            "English"
        );
    }
}
